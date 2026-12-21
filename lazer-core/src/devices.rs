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

#[cfg(test)]
mod tests {
    use super::group_models;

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
