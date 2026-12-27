//! #137. Only the command collection has Feature 8. Input is a sibling PDO.
use super::*;

fn channels<'a>(
    scan: &'a crate::hid::GroupedEnumerateReport,
    old: &HidInterface,
) -> Option<(&'a HidInterface, &'a HidInterface)> {
    let group = scan.physical_groups.get(&old.path.to_ascii_lowercase())?;
    let mut tx = None;
    let mut rx = None;
    let mut aux = false;
    for i in &scan.report.interfaces {
        if (i.vendor_id, i.product_id) != (0x25a7, 0xfa93)
            || scan.physical_groups.get(&i.path.to_ascii_lowercase()) != Some(group)
        {
            continue;
        }
        match (
            i.usage_page,
            i.usage,
            i.input_len,
            i.output_len,
            i.feature_len,
        ) {
            (0xff02, 2, 0, 0, 17) if tx.is_none() => tx = Some(i),
            (0xff01, 0, 17, 0, 0) if rx.is_none() => rx = Some(i),
            (0xff04, 2, 0, 0, 8) => aux = true,
            (0xff02, 2, ..) | (0xff01, 0, ..) => return None,
            _ => {}
        }
    }
    let (tx, rx) = (tx?, rx?);
    (aux && tx.path.eq_ignore_ascii_case(&old.path)
        && tx.serial == old.serial
        && tx.product == old.product
        && match_entry(tx)?.proto == ProtoKind::Em905Split)
        .then_some((tx, rx))
}

fn parse(r: &[u8]) -> Option<Parsed> {
    if r.len() != 17 || r[6] == 0 || r[7] > 2 {
        return None;
    }
    valid_compx17(r)?;
    let mut pct = r[6];
    let mut charging = r[7] != 0;
    let mv = if r[0] == 9 {
        charging |= pct & 0x80 != 0;
        pct &= 0x7f;
        if (r[5] == 1 || r[4] == 10) && pct <= 10 {
            pct *= 10;
        }
        None
    } else {
        let raw = u16::from_be_bytes([r[8], r[9]]);
        (1000..=6000).contains(&raw).then_some(raw)
    };
    (1..=100)
        .contains(&pct)
        .then(|| exact_battery(pct, Some(pct < 100 && charging), mv))
}

pub(super) fn query(api: &HidApi, old: &HidInterface) -> Result<Parsed, String> {
    let scan = crate::hid::enumerate_all_grouped_report(api)?;
    let (tx, rx) = channels(&scan, old).ok_or(UNAVAILABLE)?;
    if !descriptor::Descriptor::open(api, tx)
        .is_some_and(|d| d.feature_byte_report(tx, 8, 17) || d.initialized_feature_report(tx, 8))
        || !descriptor::Descriptor::open(api, rx)
            .is_some_and(|d| d.input_report_ids(rx, 17, &[8, 9]))
    {
        return Err(UNAVAILABLE.into());
    }
    let mut input = HidDevice::open_read_only(rx)?;
    let mut command = feature::FeatureChannel::open(tx)?;
    command.send(&build_compx17_battery(), QUERY_TIMEOUT_MS)?;
    let deadline = Instant::now() + Duration::from_millis(700);
    for _ in 0..16 {
        let left = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u32;
        if left == 0 {
            break;
        }
        let Some(r) = input.read_report(left) else {
            break;
        };
        if let Some(parsed) = parse(&r) {
            return Ok(parsed);
        }
    }
    Err(UNAVAILABLE.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_input_must_belong_to_one_receiver() {
        let make = |n, page, usage, input_len, feature_len| HidInterface {
            path: format!("mi_{n}"),
            vendor_id: 0x25a7,
            product_id: 0xfa93,
            product: "2.4G Wireless Receiver".into(),
            serial: String::new(),
            usage_page: page,
            usage,
            input_len,
            output_len: 0,
            feature_len,
        };
        let tx = make(1, 0xff02, 2, 0, 17);
        let rx = make(2, 0xff01, 0, 17, 0);
        let aux = make(3, 0xff04, 2, 0, 8);
        let mut scan = crate::hid::GroupedEnumerateReport {
            physical_groups: [&tx, &rx, &aux]
                .iter()
                .map(|i| (i.path.clone(), "a".into()))
                .collect(),
            report: crate::hid::EnumerateReport {
                interfaces: vec![tx.clone(), rx.clone(), aux],
                skipped: vec![],
            },
        };
        assert!(channels(&scan, &tx).is_some());
        scan.physical_groups.insert(rx.path.clone(), "b".into());
        assert!(channels(&scan, &tx).is_none());
        scan.physical_groups.insert(rx.path.clone(), "a".into());
        scan.report.interfaces.push(rx);
        assert!(channels(&scan, &tx).is_none());
    }

    #[test]
    fn split_battery_ignores_echo_bad_checksum_and_short_frames() {
        let mut q = build_compx17_battery();
        assert_eq!(q[16], 0x49);
        assert!(parse(&q).is_none());
        q[6] = 54;
        assert!(parse(&q).is_none());
        q[16] -= 54;
        assert!(parse(&q[..16]).is_none());
        assert_eq!(parse(&q), Some(exact_battery(54, Some(false), None)));
        q[0] = 9;
        q[5] = 1;
        q[6] = 0x85;
        q[16] = compx_checksum(q[..16].try_into().unwrap());
        assert_eq!(parse(&q), Some(exact_battery(50, Some(true), None)));
    }
}
