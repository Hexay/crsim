use std::io::Read;

use crsim_env::schema::{ENTITY_INTS, H_ENTITY_COUNT, HEADER_INTS, SEAT_INTS};

use super::*;

fn written(labels: &Labels, format: Format) -> (Value, Vec<u8>) {
    let path = std::env::temp_dir().join(format!("crsim-label-{}-{format:?}.lbl.zst", std::process::id()));
    write(&path, "x", labels, None, format).unwrap();
    let mut raw = Vec::new();
    zstd::Decoder::new(std::fs::File::open(&path).unwrap()).unwrap().read_to_end(&mut raw).unwrap();
    std::fs::remove_file(&path).unwrap();
    let magic = if format == Format::Dense { MAGIC } else { MAGIC_RAGGED };
    assert_eq!(&raw[..magic.len()], magic);
    let body = &raw[magic.len()..];
    let newline = body.iter().position(|b| *b == b'\n').unwrap();
    (serde_json::from_slice(&body[..newline]).unwrap(), body[newline + 1..].to_vec())
}

fn i32s(bytes: &[u8]) -> Vec<i32> {
    bytes.as_chunks::<4>().0.iter().map(|b| i32::from_le_bytes(*b)).collect()
}

#[test]
fn writes_magic_header_and_arrays() {
    let mut labels = Labels::new(5, 2, 3);
    labels.add(&[7, -1, 0, 0], &[1, 0, 1, 0, 0, 0], 0, 2, 0, 0);
    let (header, arrays) = written(&labels, Format::Dense);
    assert_eq!((header["rows"].as_u64(), header["source"].as_str()), (Some(1), Some("x")));
    assert_eq!(arrays.len(), 2 * 4 + 3 + 4 * 4);
    assert_eq!(&arrays[4..8], &(-1i32).to_le_bytes());
}

/// Format 2 decoded as the spec says: zero-filled observations, each row's header and stored entity rows.
fn decode_ragged(header: &Value, arrays: &[u8]) -> (Vec<i32>, Vec<u8>, Vec<i32>) {
    let n = |k: &str| header[k].as_u64().unwrap() as usize;
    let (rows, seat_ints, hi, ei, total, actions) =
        (n("rows"), n("seat_ints"), n("header_ints"), n("entity_ints"), n("entity_rows"), n("actions"));
    let counts = i32s(&arrays[..rows * 4]);
    let mut at = rows * 4;
    let headers = i32s(&arrays[at..at + rows * hi * 4]);
    at += rows * hi * 4;
    let entities = i32s(&arrays[at..at + total * ei * 4]);
    at += total * ei * 4;
    let mut observations = vec![0; rows * seat_ints];
    let mut taken = 0;
    for (r, c) in counts.iter().enumerate() {
        let o = &mut observations[r * seat_ints..(r + 1) * seat_ints];
        o[..hi].copy_from_slice(&headers[r * hi..(r + 1) * hi]);
        let len = *c as usize * ei;
        o[hi..hi + len].copy_from_slice(&entities[taken..taken + len]);
        taken += len;
    }
    let masks = arrays[at..at + rows * actions].to_vec();
    (observations, masks, i32s(&arrays[at + rows * actions..]))
}

#[test]
fn ragged_decodes_to_the_dense_arrays() {
    let mut labels = Labels::new(5, SEAT_INTS, 3);
    let mut observation = vec![0; 2 * SEAT_INTS];
    observation[0] = 9;
    observation[H_ENTITY_COUNT] = 3;
    observation[SEAT_INTS + H_ENTITY_COUNT] = 2;
    observation[HEADER_INTS + 2 * ENTITY_INTS + 1] = -4;
    observation[SEAT_INTS + 3] = 1;
    labels.add(&observation, &[1, 0, 1, 0, 1, 1], 0, 2, 10, 0);
    labels.add(&observation, &[1, 0, 1, 0, 1, 1], 1, 0, 10, 4);
    let (header, arrays) = written(&labels, Format::Ragged);
    assert_eq!((header["format"].as_u64(), header["entity_rows"].as_u64()), (Some(2), Some(3)));
    let (observations, masks, rest) = decode_ragged(&header, &arrays);
    assert_eq!(observations, labels.dense_observations());
    let (_, dense) = written(&labels, Format::Dense);
    assert_eq!(i32s(&dense[..observations.len() * 4]), observations);
    assert_eq!(masks, labels.masks);
    let dense: Vec<i32> = [&labels.actions, &labels.ticks, &labels.seats, &labels.flags].into_iter().flatten().copied().collect();
    assert_eq!(rest, dense);
}
