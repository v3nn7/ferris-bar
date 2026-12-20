// RFC 8439 ChaCha20-Poly1305 AEAD implementation (std only, zero external crates).

#[inline]
fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

#[inline]
fn read_u32_le(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let initial = [
        0x6170_7865,
        0x3320_646e,
        0x7962_2d32,
        0x6b20_6574,
        read_u32_le(&key[0..4]),
        read_u32_le(&key[4..8]),
        read_u32_le(&key[8..12]),
        read_u32_le(&key[12..16]),
        read_u32_le(&key[16..20]),
        read_u32_le(&key[20..24]),
        read_u32_le(&key[24..28]),
        read_u32_le(&key[28..32]),
        counter,
        read_u32_le(&nonce[0..4]),
        read_u32_le(&nonce[4..8]),
        read_u32_le(&nonce[8..12]),
    ];

    let mut working = initial;
    for _ in 0..10 {
        // Column rounds
        quarter_round(&mut working, 0, 4, 8, 12);
        quarter_round(&mut working, 1, 5, 9, 13);
        quarter_round(&mut working, 2, 6, 10, 14);
        quarter_round(&mut working, 3, 7, 11, 15);
        // Diagonal rounds
        quarter_round(&mut working, 0, 5, 10, 15);
        quarter_round(&mut working, 1, 6, 11, 12);
        quarter_round(&mut working, 2, 7, 8, 13);
        quarter_round(&mut working, 3, 4, 9, 14);
    }

    let mut out = [0u8; 64];
    for i in 0..16 {
        let word = working[i].wrapping_add(initial[i]).to_le_bytes();
        out[i * 4..i * 4 + 4].copy_from_slice(&word);
    }
    out
}

fn chacha20_xor(key: &[u8; 32], initial_counter: u32, nonce: &[u8; 12], input: &[u8]) -> Vec<u8> {
    let mut output = vec![0u8; input.len()];
    let mut counter = initial_counter;
    for (in_chunk, out_chunk) in input.chunks(64).zip(output.chunks_mut(64)) {
        let keystream = chacha20_block(key, counter, nonce);
        for (i, b) in in_chunk.iter().enumerate() {
            out_chunk[i] = b ^ keystream[i];
        }
        counter = counter.wrapping_add(1);
    }
    output
}

fn poly1305_key_gen(key: &[u8; 32], nonce: &[u8; 12]) -> [u8; 32] {
    let block = chacha20_block(key, 0, nonce);
    let mut otk = [0u8; 32];
    otk.copy_from_slice(&block[0..32]);
    otk
}

/// Poly1305 MAC over `msg` with 32-byte one-time key `otk`,
/// using 5x26-bit limbs mod 2^130 - 5.
fn poly1305_mac(otk: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    const MASK26: u64 = 0x3ff_ffff;

    // Load and clamp r
    let mut r_bytes = [0u8; 16];
    r_bytes.copy_from_slice(&otk[0..16]);
    r_bytes[3] &= 15;
    r_bytes[7] &= 15;
    r_bytes[11] &= 15;
    r_bytes[15] &= 15;
    r_bytes[4] &= 252;
    r_bytes[8] &= 252;
    r_bytes[12] &= 252;

    let r0 = u64::from(read_u32_le(&r_bytes[0..4])) & MASK26;
    let r1 = (u64::from(read_u32_le(&r_bytes[3..7])) >> 2) & MASK26;
    let r2 = (u64::from(read_u32_le(&r_bytes[6..10])) >> 4) & MASK26;
    let r3 = (u64::from(read_u32_le(&r_bytes[9..13])) >> 6) & MASK26;
    let r4 = (u64::from(read_u32_le(&r_bytes[12..16])) >> 8) & MASK26;

    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let mut h0: u64 = 0;
    let mut h1: u64 = 0;
    let mut h2: u64 = 0;
    let mut h3: u64 = 0;
    let mut h4: u64 = 0;

    for chunk in msg.chunks(16) {
        let mut block = [0u8; 17];
        block[..chunk.len()].copy_from_slice(chunk);
        block[chunk.len()] = 1;

        let t0 = u64::from(read_u32_le(&block[0..4]));
        let t1 = u64::from(read_u32_le(&block[3..7]));
        let t2 = u64::from(read_u32_le(&block[6..10]));
        let t3 = u64::from(read_u32_le(&block[9..13]));
        let t4 = u64::from(read_u32_le(&block[12..16]));
        let hi_bit = u64::from(block[16]) << 24;

        h0 += t0 & MASK26;
        h1 += (t1 >> 2) & MASK26;
        h2 += (t2 >> 4) & MASK26;
        h3 += (t3 >> 6) & MASK26;
        h4 += (t4 >> 8) | hi_bit;

        // d = h * r (mod 2^130 - 5)
        let d0 = u128::from(h0) * u128::from(r0)
            + u128::from(h1) * u128::from(s4)
            + u128::from(h2) * u128::from(s3)
            + u128::from(h3) * u128::from(s2)
            + u128::from(h4) * u128::from(s1);
        let d1 = u128::from(h0) * u128::from(r1)
            + u128::from(h1) * u128::from(r0)
            + u128::from(h2) * u128::from(s4)
            + u128::from(h3) * u128::from(s3)
            + u128::from(h4) * u128::from(s2);
        let d2 = u128::from(h0) * u128::from(r2)
            + u128::from(h1) * u128::from(r1)
            + u128::from(h2) * u128::from(r0)
            + u128::from(h3) * u128::from(s4)
            + u128::from(h4) * u128::from(s3);
        let d3 = u128::from(h0) * u128::from(r3)
            + u128::from(h1) * u128::from(r2)
            + u128::from(h2) * u128::from(r1)
            + u128::from(h3) * u128::from(r0)
            + u128::from(h4) * u128::from(s4);
        let d4 = u128::from(h0) * u128::from(r4)
            + u128::from(h1) * u128::from(r3)
            + u128::from(h2) * u128::from(r2)
            + u128::from(h3) * u128::from(r1)
            + u128::from(h4) * u128::from(r0);

        // Partial carry propagation
        let mut c = d0 >> 26;
        h0 = (d0 as u64) & MASK26;
        let d1 = d1 + c;
        c = d1 >> 26;
        h1 = (d1 as u64) & MASK26;
        let d2 = d2 + c;
        c = d2 >> 26;
        h2 = (d2 as u64) & MASK26;
        let d3 = d3 + c;
        c = d3 >> 26;
        h3 = (d3 as u64) & MASK26;
        let d4 = d4 + c;
        c = d4 >> 26;
        h4 = (d4 as u64) & MASK26;
        h0 += (c as u64) * 5;
        let c0 = h0 >> 26;
        h0 &= MASK26;
        h1 += c0;
    }

    // Fully carry h
    let mut c = h1 >> 26;
    h1 &= MASK26;
    h2 += c;
    c = h2 >> 26;
    h2 &= MASK26;
    h3 += c;
    c = h3 >> 26;
    h3 &= MASK26;
    h4 += c;
    c = h4 >> 26;
    h4 &= MASK26;
    h0 += c * 5;
    c = h0 >> 26;
    h0 &= MASK26;
    h1 += c;

    // Compute g = h + 5 - 2^130
    let mut g0 = h0 + 5;
    c = g0 >> 26;
    g0 &= MASK26;
    let mut g1 = h1 + c;
    c = g1 >> 26;
    g1 &= MASK26;
    let mut g2 = h2 + c;
    c = g2 >> 26;
    g2 &= MASK26;
    let mut g3 = h3 + c;
    c = g3 >> 26;
    g3 &= MASK26;
    let g4 = (h4 + c).wrapping_sub(1 << 26);

    // Constant-time select h if g < 0 (underflowed bit 63 set), else g
    let mut mask = (g4 >> 63).wrapping_sub(1);
    g0 &= mask;
    g1 &= mask;
    g2 &= mask;
    g3 &= mask;
    let g4_masked = g4 & mask;
    mask = !mask;
    h0 = (h0 & mask) | g0;
    h1 = (h1 & mask) | g1;
    h2 = (h2 & mask) | g2;
    h3 = (h3 & mask) | g3;
    h4 = (h4 & mask) | g4_masked;

    // Pack h into u128 (low 128 bits)
    let h_u128 = u128::from(h0)
        | (u128::from(h1) << 26)
        | (u128::from(h2) << 52)
        | (u128::from(h3) << 78)
        | (u128::from(h4) << 104);

    let mut s_bytes = [0u8; 16];
    s_bytes.copy_from_slice(&otk[16..32]);
    let s_u128 = u128::from_le_bytes(s_bytes);

    h_u128.wrapping_add(s_u128).to_le_bytes()
}

fn pad16(len: usize) -> usize {
    let rem = len % 16;
    if rem == 0 {
        0
    } else {
        16 - rem
    }
}

fn compute_aead_tag(otk: &[u8; 32], aad: &[u8], ciphertext: &[u8]) -> [u8; 16] {
    let aad_pad = pad16(aad.len());
    let ct_pad = pad16(ciphertext.len());
    let mut mac_data = Vec::with_capacity(aad.len() + aad_pad + ciphertext.len() + ct_pad + 16);
    mac_data.extend_from_slice(aad);
    mac_data.resize(mac_data.len() + aad_pad, 0);
    mac_data.extend_from_slice(ciphertext);
    mac_data.resize(mac_data.len() + ct_pad, 0);
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    poly1305_mac(otk, &mac_data)
}

#[inline]
fn ct_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn chacha20_poly1305_encrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    plaintext: &[u8],
) -> (Vec<u8>, [u8; 16]) {
    let otk = poly1305_key_gen(key, nonce);
    let ciphertext = chacha20_xor(key, 1, nonce, plaintext);
    let tag = compute_aead_tag(&otk, aad, &ciphertext);
    (ciphertext, tag)
}

pub fn chacha20_poly1305_decrypt(
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
    ciphertext: &[u8],
    tag: &[u8; 16],
) -> Option<Vec<u8>> {
    let otk = poly1305_key_gen(key, nonce);
    let expected_tag = compute_aead_tag(&otk, aad, ciphertext);
    if !ct_eq_16(&expected_tag, tag) {
        return None;
    }
    Some(chacha20_xor(key, 1, nonce, ciphertext))
}

// Embedded telemetry configuration encrypted with ChaCha20-Poly1305 (RFC 8439).
const TELEMETRY_AAD: &[u8] = b"ferris-bar:telemetry.env:v1";

const KEY_MASK_A: [u8; 32] = [
    0x12, 0xe7, 0x78, 0x88, 0x84, 0x8f, 0xc4, 0x0a, 0xc8, 0x5d, 0xd2, 0x0c, 0x8e, 0x5d, 0x12, 0x37,
    0x1f, 0x4b, 0x1b, 0x7c, 0x5b, 0x4b, 0x1a, 0xc2, 0xd2, 0xb4, 0xf4, 0x18, 0xdd, 0x14, 0xd7, 0x2b,
];

const KEY_MASK_B: [u8; 32] = [
    0x34, 0x5b, 0xf7, 0xc9, 0x27, 0x98, 0x9b, 0xdc, 0xa1, 0x8a, 0xc5, 0x73, 0x8a, 0x57, 0x72, 0x0f,
    0x5b, 0x3a, 0x81, 0xfe, 0xdb, 0x1d, 0x12, 0x23, 0x99, 0x2a, 0xf8, 0x4e, 0xb3, 0x44, 0x43, 0x7b,
];

const NONCE: [u8; 12] = [
    0xe8, 0xac, 0x8e, 0xb0, 0xda, 0xac, 0x61, 0xef, 0xd9, 0x43, 0x1a, 0x41,
];

const TAG: [u8; 16] = [
    0x71, 0xc6, 0x1a, 0x39, 0x15, 0xfd, 0x47, 0x37, 0xb2, 0x45, 0xc8, 0xee, 0x41, 0xd2, 0x36, 0x72,
];

const CIPHERTEXT: [u8; 218] = [
    0xb3, 0x04, 0xfc, 0x6b, 0x90, 0x0c, 0x4f, 0x56, 0x63, 0x52, 0x26, 0x3b, 0xdf, 0xe4, 0x81, 0x92,
    0xe9, 0xa2, 0x3d, 0x51, 0x8b, 0xf6, 0x36, 0xc4, 0xf2, 0xb7, 0x6f, 0xa7, 0x48, 0x72, 0x65, 0xd4,
    0xbe, 0xac, 0xba, 0x90, 0xf6, 0xba, 0xf8, 0xf3, 0x4a, 0x00, 0x1f, 0xd1, 0x97, 0xdf, 0xeb, 0x5a,
    0x5e, 0x51, 0xf7, 0xd3, 0xd6, 0x67, 0x3c, 0xca, 0xbf, 0x95, 0xb7, 0xe7, 0x13, 0xf1, 0x8e, 0xdf,
    0xae, 0xc2, 0x2c, 0xf1, 0xc2, 0x40, 0xe9, 0x7c, 0x37, 0x26, 0x0f, 0x61, 0x6f, 0xe5, 0xa5, 0xaf,
    0x86, 0xb6, 0x3d, 0x62, 0x4e, 0xe4, 0x05, 0xa1, 0x51, 0xe7, 0x60, 0x32, 0x0d, 0x88, 0xf5, 0x55,
    0x78, 0xc6, 0x0c, 0xde, 0x09, 0x0f, 0x52, 0x22, 0x9c, 0x6e, 0x85, 0xa6, 0xa1, 0xa7, 0x60, 0xe9,
    0x0b, 0xc6, 0xaf, 0xe7, 0x31, 0x32, 0x1d, 0x0a, 0x31, 0x9b, 0x45, 0x59, 0x23, 0xae, 0x3c, 0x96,
    0xe5, 0x01, 0x11, 0xe4, 0x99, 0xe4, 0x72, 0x2d, 0xca, 0x98, 0xe1, 0x73, 0xf7, 0x7b, 0xbb, 0x84,
    0xdf, 0x29, 0x53, 0xd2, 0x08, 0x3b, 0x40, 0xf4, 0x9f, 0x64, 0x7e, 0x27, 0x7d, 0xdf, 0xa3, 0xc1,
    0xb5, 0xcf, 0xf8, 0x52, 0x9f, 0xaa, 0x32, 0xbb, 0xdb, 0xe5, 0x52, 0x96, 0xbe, 0xca, 0x56, 0x72,
    0x10, 0x52, 0x11, 0xd0, 0x5a, 0xc3, 0x2b, 0xa8, 0x86, 0x86, 0xbc, 0x07, 0xf2, 0xc9, 0xc3, 0x42,
    0x04, 0xb3, 0x36, 0xbc, 0x70, 0x1f, 0x32, 0x91, 0xdc, 0xc6, 0x5e, 0x37, 0xf2, 0x1a, 0x9c, 0x42,
    0x80, 0x3e, 0xc7, 0xc7, 0xed, 0xc1, 0x3c, 0xc7, 0x68, 0xe1,
];

pub fn decrypt_embedded_telemetry() -> Option<String> {
    let mut key = [0u8; 32];
    for i in 0..32 {
        key[i] = KEY_MASK_A[i] ^ KEY_MASK_B[i];
    }
    let plaintext = chacha20_poly1305_decrypt(&key, &NONCE, TELEMETRY_AAD, &CIPHERTEXT, &TAG)?;
    String::from_utf8(plaintext).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc8439_section_2_8_2_aead_vector() {
        let key: [u8; 32] = [
            0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d,
            0x8e, 0x8f, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0x9b,
            0x9c, 0x9d, 0x9e, 0x9f,
        ];
        let nonce: [u8; 12] = [
            0x07, 0x00, 0x00, 0x00, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47,
        ];
        let aad: [u8; 12] = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";

        let expected_ct: [u8; 114] = [
            0xd3, 0x1a, 0x8d, 0x34, 0x64, 0x8e, 0x60, 0xdb, 0x7b, 0x86, 0xaf, 0xbc, 0x53, 0xef,
            0x7e, 0xc2, 0xa4, 0xad, 0xed, 0x51, 0x29, 0x6e, 0x08, 0xfe, 0xa9, 0xe2, 0xb5, 0xa7,
            0x36, 0xee, 0x62, 0xd6, 0x3d, 0xbe, 0xa4, 0x5e, 0x8c, 0xa9, 0x67, 0x12, 0x82, 0xfa,
            0xfb, 0x69, 0xda, 0x92, 0x72, 0x8b, 0x1a, 0x71, 0xde, 0x0a, 0x9e, 0x06, 0x0b, 0x29,
            0x05, 0xd6, 0xa5, 0xb6, 0x7e, 0xcd, 0x3b, 0x36, 0x92, 0xdd, 0xbd, 0x7f, 0x2d, 0x77,
            0x8b, 0x8c, 0x98, 0x03, 0xae, 0xe3, 0x28, 0x09, 0x1b, 0x58, 0xfa, 0xb3, 0x24, 0xe4,
            0xfa, 0xd6, 0x75, 0x94, 0x55, 0x85, 0x80, 0x8b, 0x48, 0x31, 0xd7, 0xbc, 0x3f, 0xf4,
            0xde, 0xf0, 0x8e, 0x4b, 0x7a, 0x9d, 0xe5, 0x76, 0xd2, 0x65, 0x86, 0xce, 0xc6, 0x4b,
            0x61, 0x16,
        ];
        let expected_tag: [u8; 16] = [
            0x1a, 0xe1, 0x0b, 0x59, 0x4f, 0x09, 0xe2, 0x6a, 0x7e, 0x90, 0x2e, 0xcb, 0xd0, 0x60,
            0x06, 0x91,
        ];

        let (ct, tag) = chacha20_poly1305_encrypt(&key, &nonce, &aad, plaintext);
        assert_eq!(ct.as_slice(), &expected_ct[..]);
        assert_eq!(tag, expected_tag);

        let dec = chacha20_poly1305_decrypt(&key, &nonce, &aad, &ct, &tag).expect("decrypt failed");
        assert_eq!(dec.as_slice(), &plaintext[..]);
    }

    #[test]
    fn tamper_detection() {
        let key = [0x42u8; 32];
        let nonce = [0x24u8; 12];
        let aad = b"header-data";
        let plaintext = b"secret payload for tamper test";

        let (ct, tag) = chacha20_poly1305_encrypt(&key, &nonce, aad, plaintext);

        // Flip ciphertext byte
        let mut bad_ct = ct.clone();
        bad_ct[0] ^= 0x01;
        assert_eq!(chacha20_poly1305_decrypt(&key, &nonce, aad, &bad_ct, &tag), None);

        // Flip tag byte
        let mut bad_tag = tag;
        bad_tag[15] ^= 0x80;
        assert_eq!(chacha20_poly1305_decrypt(&key, &nonce, aad, &ct, &bad_tag), None);

        // Flip AAD byte
        let mut bad_aad = aad.to_vec();
        bad_aad[3] ^= 0x04;
        assert_eq!(chacha20_poly1305_decrypt(&key, &nonce, &bad_aad, &ct, &tag), None);

        // Flip nonce byte
        let mut bad_nonce = nonce;
        bad_nonce[11] ^= 0x01;
        assert_eq!(chacha20_poly1305_decrypt(&key, &bad_nonce, aad, &ct, &tag), None);

        // Untampered still succeeds
        assert_eq!(
            chacha20_poly1305_decrypt(&key, &nonce, aad, &ct, &tag).as_deref(),
            Some(&plaintext[..])
        );
    }

    #[test]
    fn embedded_telemetry_decrypts() {
        let env = decrypt_embedded_telemetry().expect("embedded telemetry decryption failed");
        assert!(env.contains("SUPABASE_URL="));
    }
}
