use std::collections::BTreeMap;

use serde::Serialize;

/// A Razer HID product model. Multiple connected units of the same model
/// are represented by one row. The model ID contains only vendor and product IDs.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Device {
    /// Stable model identifier based on vendor and product IDs.
    pub id: String,
    /// Product name reported by the HID descriptor.
    pub name: String,
}

/// Enumerate connected Razer HID devices.
///
/// The scan does not expose descriptor serial numbers. Results are grouped by
/// product model, so multiple units of one model appear as a single row.
pub fn scan() -> Result<Vec<Device>, String> {
    const RAZER_VENDOR_ID: u16 = 0x1532;

    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let models = api
        .device_list()
        .filter(|info| info.vendor_id() == RAZER_VENDOR_ID)
        .map(|info| (info.vendor_id(), info.product_id(), info.product_string()));
    Ok(group_models(models))
}

fn group_models<'a>(models: impl IntoIterator<Item = (u16, u16, Option<&'a str>)>) -> Vec<Device> {
    let mut names = BTreeMap::<_, Option<&str>>::new();
    for (vendor, product, product_name) in models {
        let name = names.entry((vendor, product)).or_default();
        if let Some(candidate) = product_name.map(str::trim).filter(|name| !name.is_empty()) {
            *name = Some(name.map_or(candidate, |existing| existing.min(candidate)));
        }
    }
    names
        .into_iter()
        .map(|((vendor, product), name)| Device {
            id: format!("{vendor:04x}:{product:04x}"),
            name: name.unwrap_or("Razer device").to_owned(),
        })
        .collect()
}

/// One HID interface of a Razer device, as listed in a support report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Interface {
    pub vendor: u16,
    pub product: u16,
    pub name: String,
    pub maker: String,
    pub release: u16,
    pub interface: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub path: String,
}

/// Lists every Razer HID interface (not grouped) for a support report.
/// Enumeration only: nothing is sent to any device. Serial numbers are left out.
pub fn report() -> Result<String, String> {
    const RAZER_VENDOR_ID: u16 = 0x1532;
    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let list: Vec<Interface> = api
        .device_list()
        .filter(|info| info.vendor_id() == RAZER_VENDOR_ID)
        .map(|info| Interface {
            vendor: info.vendor_id(),
            product: info.product_id(),
            name: info.product_string().unwrap_or("").trim().to_owned(),
            maker: info.manufacturer_string().unwrap_or("").trim().to_owned(),
            release: info.release_number(),
            interface: info.interface_number(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            path: info.path().to_string_lossy().into_owned(),
        })
        .collect();
    Ok(format_report(&list))
}

/// Formats interfaces, sorted by product, interface, usage page and usage.
pub fn format_report(list: &[Interface]) -> String {
    let mut list = list.to_vec();
    list.sort_by(|a, b| {
        (
            a.vendor,
            a.product,
            a.interface,
            a.usage_page,
            a.usage,
            &a.path,
        )
            .cmp(&(
                b.vendor,
                b.product,
                b.interface,
                b.usage_page,
                b.usage,
                &b.path,
            ))
    });
    let mut out = format!("Razer HID interfaces: {}\n", list.len());
    for d in &list {
        out += &format!(
            "\n{:04x}:{:04x}  {}\n  manufacturer: {}\n  release: {:04x}\n  interface: {}\n  usage page: {:04x}  usage: {:04x}\n  path: {}\n",
            d.vendor,
            d.product,
            if d.name.is_empty() {
                "(no name)"
            } else {
                &d.name
            },
            if d.maker.is_empty() {
                "(none)"
            } else {
                &d.maker
            },
            d.release,
            d.interface,
            d.usage_page,
            d.usage,
            d.path,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Interface, format_report, group_models};

    #[test]
    fn report_lists_each_interface_sorted() {
        let a = Interface {
            vendor: 0x1532,
            product: 0x02d5,
            name: "Razer BlackWidow V4 Tenkeyless HyperSpeed".into(),
            maker: "Razer".into(),
            release: 0x0200,
            interface: 3,
            usage_page: 0xff00,
            usage: 0x0001,
            path: "\\\\?\\hid#b".into(),
        };
        let b = Interface {
            interface: 0,
            usage_page: 0x0001,
            usage: 0x0006,
            name: String::new(),
            path: "\\\\?\\hid#a".into(),
            ..a.clone()
        };
        let text = format_report(&[a, b]);
        assert!(text.starts_with("Razer HID interfaces: 2\n"));
        let first = text.find("usage page: 0001  usage: 0006").unwrap();
        let second = text.find("usage page: ff00  usage: 0001").unwrap();
        assert!(first < second);
        assert!(text.contains("1532:02d5  (no name)"));
        assert!(text.contains("1532:02d5  Razer BlackWidow V4 Tenkeyless HyperSpeed"));
        assert!(text.contains("release: 0200"));
        assert!(text.contains("interface: 3"));
    }

    #[test]
    fn groups_models_sorts_and_uses_fallback_name() {
        let devices = group_models([
            (0x1532, 0x0002, None),
            (0x1532, 0x0001, None),
            (0x1532, 0x0002, Some("Second")),
            (0x1532, 0x0002, Some("Third")),
        ]);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].id, "1532:0001");
        assert_eq!(devices[0].name, "Razer device");
        assert_eq!(devices[1].id, "1532:0002");
        assert_eq!(devices[1].name, "Second");
    }
}
