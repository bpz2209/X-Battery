//! V98Pro V4 8K. Direct 0x87 and encapsulated 0x66 share the same inner report.
use super::*;

type Frame = [u8; 64];
fn sum(bytes: &[u8]) -> u8 {
    bytes.iter().copied().fold(0, u8::wrapping_add)
}

fn fragment(id: u8, seq: u8, index: u8, data: &[u8]) -> Frame {
    let mut out = [0; 64];
    out[..5].copy_from_slice(&[
        id,
        0x66,
        5 | ((seq & 4) << 5),
        index | ((seq & 2) << 6),
        data.len() as u8 | ((seq & 1) << 7),
    ]);
    let end = 5 + data.len();
    out[5..end].copy_from_slice(data);
    out[end] = sum(&out[1..end]);
    out
}

fn ack(frame: &Frame) -> Frame {
    let mut a = [0; 64];
    a[..5].copy_from_slice(&frame[..5]);
    a[4] &= 0x80;
    a[5] = sum(&a[1..5]);
    a
}

#[derive(Default)]
struct Assembly {
    body: Vec<u8>,
    previous: Option<Frame>,
}

impl Assembly {
    // Only acknowledge an in-order frame or an exact retransmission.
    fn push(&mut self, frame: &Frame) -> Option<Option<Parsed>> {
        let index = frame[3] & 127;
        let len = (frame[4] & 127) as usize;
        if frame[1] != 0x66
            || frame[2] & 127 != 5
            || !(1..=5).contains(&index)
            || !(1..=14).contains(&len)
            || sum(&frame[1..5 + len]) != frame[5 + len]
        {
            return None;
        }
        if self.previous.as_ref() == Some(frame) {
            return Some(None);
        }
        if index == 1 {
            self.body.clear();
        }
        if self.body.len() != usize::from(index - 1) * 14 || (index < 5 && len != 14) {
            return None;
        }
        self.previous = Some(*frame);
        self.body.extend_from_slice(&frame[5..5 + len]);
        if index < 5 {
            return Some(None);
        }
        let data = std::mem::take(&mut self.body);
        let mut inner = [frame[0]; 64];
        match data.len() {
            63 => inner[1..].copy_from_slice(&data),
            64 => inner.copy_from_slice(&data),
            _ => return Some(None),
        }
        Some(parse_vgn_v4_direct(&inner, frame[0]))
    }
}

trait Link {
    fn send(&mut self, frame: &Frame, ms: u32) -> bool;
    fn receive(&mut self, ms: u32) -> Option<Frame>;
}
impl Link for HidDevice {
    fn send(&mut self, frame: &Frame, ms: u32) -> bool {
        self.write_continuation(frame, ms)
    }
    fn receive(&mut self, ms: u32) -> Option<Frame> {
        self.read_report(ms)?.try_into().ok()
    }
}

fn remaining(deadline: Instant) -> Option<u32> {
    let ms = deadline
        .saturating_duration_since(Instant::now())
        .as_millis() as u32;
    (ms > 0).then_some(ms)
}

fn exchange(dev: &mut impl Link, req: &Frame, start: u8) -> Option<Parsed> {
    let until = Instant::now() + Duration::from_secs(2);
    let mut rx = Assembly::default();
    let mut index = 1;
    let mut attempts = 0;
    let mut wait = Instant::now();
    for _ in 0..96 {
        if index <= 5 && Instant::now() >= wait {
            if attempts == 3 {
                return None;
            }
            let pos = usize::from(index - 1) * 14;
            let tx = fragment(
                req[0],
                start.wrapping_add(index),
                index,
                &req[pos..64.min(pos + 14)],
            );
            if !dev.send(&tx, remaining(until)?.min(150)) {
                return None;
            }
            attempts += 1;
            wait = until.min(Instant::now() + Duration::from_millis(150));
        }
        let Some(ms) = remaining(wait) else {
            remaining(until)?;
            continue;
        };
        let Some(r) = dev.receive(ms) else {
            if index > 5 {
                return None;
            }
            wait = Instant::now();
            continue;
        };
        if r[0] != req[0] {
            continue;
        }
        if let Some(direct) = parse_vgn_v4_direct(&r, req[0]) {
            return Some(direct);
        }
        if index <= 5
            && r[..6] == ack(&fragment(req[0], start.wrapping_add(index), index, &[]))[..6]
        {
            index += 1;
            attempts = 0;
            wait = if index > 5 { until } else { Instant::now() };
        } else if index >= 5 {
            // A fast receiver can send the answer ahead of the final ACK.
            if let Some(result) = rx.push(&r) {
                if !dev.send(&ack(&r), remaining(until)?.min(150)) {
                    return None;
                }
                if result.is_some() {
                    return result;
                }
                index = 6;
                wait = until;
            }
        }
    }
    None
}

pub(super) fn query(dev: &mut HidDevice, req: &Frame) -> Option<Parsed> {
    use std::sync::atomic::{AtomicU8, Ordering};
    static SEQ: AtomicU8 = AtomicU8::new(0);
    let rid = req[0];
    if let Some(r) = transact_any(dev, req, 800, |r| parse_vgn_v4_direct(r, rid).is_some()) {
        return parse_vgn_v4_direct(&r, rid);
    }
    exchange(dev, req, SEQ.fetch_add(5, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    #[derive(Default)]
    struct Bus {
        reads: VecDeque<Option<Frame>>,
        sent: Vec<Frame>,
    }
    impl Link for Bus {
        fn send(&mut self, f: &Frame, _: u32) -> bool {
            self.sent.push(*f);
            true
        }
        fn receive(&mut self, _: u32) -> Option<Frame> {
            self.reads.pop_front().flatten()
        }
    }
    #[test]
    fn retry_and_receive_before_final_ack_without_losing_queued_fragments() {
        for skip in [0, 1] {
            let mut b = Bus::default();
            let q = build_vgn_v4_req(9);
            let mut r = q;
            r[6] = 2;
            r[7] = 83;
            r[63] = 255 - sum(&r[..63]);
            b.reads.push_back(None);
            for n in 1..=4 {
                b.reads.push_back(Some(ack(&fragment(9, n, n, &[]))));
            }
            for (k, chunk) in r[skip..].chunks(14).enumerate() {
                let f = fragment(9, k as u8 + 4, k as u8 + 1, chunk);
                if k == 1 {
                    b.reads.push_back(Some(f));
                }
                b.reads.push_back(Some(f));
            }
            assert_eq!(exchange(&mut b, &q, 0), Some(exact_battery(83, None, None)));
            assert_eq!(b.sent[0], b.sent[1]);
            assert_eq!(&b.sent[0][..5], &[9, 0x66, 5, 1, 0x8e]);
            assert_eq!(b.sent.len(), 12);
        }
    }
    #[test]
    fn malformed_chunks_gaps_and_missing_ack_are_bounded() {
        let mut a = Assembly::default();
        assert!(a.push(&fragment(9, 2, 2, &[0; 14])).is_none());
        let mut bad = fragment(9, 1, 1, &[0; 14]);
        bad[19] ^= 1;
        assert!(a.push(&bad).is_none());
        bad[4] = 127;
        assert!(a.push(&bad).is_none());
        let mut b = Bus::default();
        assert_eq!(exchange(&mut b, &build_vgn_v4_req(9), 0), None);
        assert_eq!(b.sent.len(), 3);
    }
}
