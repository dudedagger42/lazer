//! Windows processor settings in the active plan. AC and DC are independent.
use std::ptr::null_mut;
use windows_sys::{
    Win32::{
        Foundation::LocalFree,
        System::{Power::*, SystemServices::*},
    },
    core::GUID,
};

type Result<T> = std::result::Result<T, String>;
#[derive(Copy, Clone, PartialEq, Debug)]
pub struct Policy {
    plan: u128,
    ac: bool,
    pub max: u32,
    pub boost: u32,
}

const SETTINGS: [GUID; 2] = [
    GUID_PROCESSOR_THROTTLE_MAXIMUM,
    GUID_PROCESSOR_PERF_BOOST_MODE,
];
trait Plans {
    fn active(&self) -> Result<u128>;
    fn get(&self, plan: u128, ac: bool, field: usize) -> Result<u32>;
    fn put(&mut self, plan: u128, ac: bool, field: usize, value: u32) -> Result<()>;
    fn reload(&mut self, plan: u128) -> Result<()>;
}
struct Windows;
fn check(code: u32) -> Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "Windows power policy error {code}. Check your power plan."
        ))
    }
}
impl Plans for Windows {
    fn active(&self) -> Result<u128> {
        let mut ptr = null_mut();
        unsafe {
            check(PowerGetActiveScheme(null_mut(), &mut ptr))?;
            if ptr.is_null() {
                return Err("No Windows power plan.".into());
            }
            let g = *ptr;
            LocalFree(ptr.cast());
            Ok((g.data1 as u128) << 96
                | (g.data2 as u128) << 80
                | (g.data3 as u128) << 64
                | u64::from_be_bytes(g.data4) as u128)
        }
    }
    fn get(&self, plan: u128, ac: bool, field: usize) -> Result<u32> {
        let mut n = 0;
        let get = if ac {
            PowerReadACValueIndex
        } else {
            PowerReadDCValueIndex
        };
        check(unsafe {
            get(
                null_mut(),
                &GUID::from_u128(plan),
                &GUID_PROCESSOR_SETTINGS_SUBGROUP,
                &SETTINGS[field],
                &mut n,
            )
        })?;
        Ok(n)
    }
    fn put(&mut self, plan: u128, ac: bool, field: usize, value: u32) -> Result<()> {
        let put = if ac {
            PowerWriteACValueIndex
        } else {
            PowerWriteDCValueIndex
        };
        check(unsafe {
            put(
                null_mut(),
                &GUID::from_u128(plan),
                &GUID_PROCESSOR_SETTINGS_SUBGROUP,
                &SETTINGS[field],
                value,
            )
        })
    }
    fn reload(&mut self, plan: u128) -> Result<()> {
        check(unsafe { PowerSetActiveScheme(null_mut(), &GUID::from_u128(plan)) })
    }
}
const STALE: &str = "Windows power plan changed. Refresh before applying.";
fn snapshot(p: &impl Plans, ac: bool) -> Result<Policy> {
    let plan = p.active()?;
    let max = p.get(plan, ac, 0)?;
    let boost = p.get(plan, ac, 1)?;
    if p.active()? != plan {
        return Err(STALE.into());
    }
    Ok(Policy {
        plan,
        ac,
        max,
        boost,
    })
}
pub fn read(ac: bool) -> Result<Policy> {
    snapshot(&Windows, ac)
}
pub fn apply(ac: bool, before: Policy, max: u32, boost: u32) -> Result<Policy> {
    change(&mut Windows, ac, before, max, boost)
}
fn change(p: &mut impl Plans, ac: bool, before: Policy, max: u32, boost: u32) -> Result<Policy> {
    if max > 100 || boost > 6 {
        return Err("Invalid CPU policy.".into());
    }
    let plan = before.plan;
    let mut expected = before;
    let mut written = [false; 2];
    let result = (|| {
        for (i, value) in [max, boost].into_iter().enumerate() {
            if snapshot(p, ac)? != expected {
                return Err(STALE.to_string());
            }
            let old = if i == 0 {
                &mut expected.max
            } else {
                &mut expected.boost
            };
            if *old != value {
                p.put(plan, ac, i, value)?;
                written[i] = true;
                *old = value;
            }
        }
        if written.contains(&true) {
            if snapshot(p, ac)? != expected {
                return Err(STALE.into());
            }
            p.reload(plan)?;
            if snapshot(p, ac)? != expected {
                return Err("Windows could not verify CPU settings.".into());
            }
        }
        Ok(expected)
    })();
    if result.is_err() && written.contains(&true) {
        // Revert only our own changes. Never reactivate a different plan.
        let mut restored = true;
        for i in [1, 0] {
            if written[i] {
                let old = [before.max, before.boost][i];
                restored &= p.get(plan, ac, i) == Ok([max, boost][i])
                    && p.put(plan, ac, i, old).is_ok()
                    && p.get(plan, ac, i) == Ok(old);
            }
        }
        restored &= match p.active() {
            Ok(id) if id == plan => p.reload(plan).is_ok(),
            Ok(_) => true,
            Err(_) => false,
        };
        if !restored {
            return Err("CPU rollback unconfirmed. Check Windows power settings.".into());
        }
    }
    result
}

impl Policy {
    pub fn same_plan(self, other: Self) -> bool {
        self.plan == other.plan && self.ac == other.ac
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Fake {
        plan: u128,
        values: [[u32; 2]; 2],
        writes: usize,
        fail: bool,
        swap: bool,
        reloads: usize,
    }
    impl Plans for Fake {
        fn active(&self) -> Result<u128> {
            Ok(self.plan)
        }
        fn get(&self, _: u128, ac: bool, i: usize) -> Result<u32> {
            Ok(self.values[ac as usize][i])
        }
        fn put(&mut self, _: u128, ac: bool, i: usize, v: u32) -> Result<()> {
            self.writes += 1;
            if self.fail && i == 1 {
                return Err("Denied".into());
            }
            self.values[ac as usize][i] = v;
            if self.swap {
                self.plan = 1;
            }
            Ok(())
        }
        fn reload(&mut self, _: u128) -> Result<()> {
            self.reloads += 1;
            Ok(())
        }
    }
    #[test]
    fn separate_sources_and_reject_stale_values() {
        let mut p = Fake::default();
        let before = snapshot(&p, true).unwrap();
        assert!(change(&mut p, false, before, 50, 1).is_err());
        let now = change(&mut p, true, before, 95, 1).unwrap();
        change(&mut p, true, now, 95, 1).unwrap();
        assert!(change(&mut p, true, before, 80, 0).is_err());
        assert_eq!(p.writes, 2);
        assert_eq!(p.values, [[0, 0], [95, 1]]);
        assert_eq!(p.reloads, 1);
    }
    #[test]
    fn partial_write_reverts_without_reactivating_stale_plan() {
        for swap in [false, true] {
            let mut p = Fake {
                fail: true,
                swap,
                ..Fake::default()
            };
            let before = snapshot(&p, false).unwrap();
            assert!(change(&mut p, false, before, 70, 1).is_err());
            assert_eq!(p.values, [[0, 0]; 2]);
            assert_eq!(p.reloads, usize::from(!swap));
        }
    }
}
