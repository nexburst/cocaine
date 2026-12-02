//! macOS power assertions via IOKit (the same mechanism `caffeinate` uses).

use core_foundation::base::TCFType;
use core_foundation::string::{CFString, CFStringRef};

type IOPMAssertionID = u32;
type IOReturn = i32;

const K_IOPM_ASSERTION_LEVEL_ON: u32 = 255;
const K_IO_RETURN_SUCCESS: IOReturn = 0;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        assertion_type: CFStringRef,
        level: u32,
        name: CFStringRef,
        id: *mut IOPMAssertionID,
    ) -> IOReturn;
    fn IOPMAssertionRelease(id: IOPMAssertionID) -> IOReturn;
}

/// What kind of sleep to prevent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Prevent idle system sleep; the display may still turn off.
    System,
    /// Prevent idle display sleep (which also keeps the system awake).
    Display,
}

impl Kind {
    fn as_cf(self) -> &'static str {
        match self {
            Kind::System => "PreventUserIdleSystemSleep",
            Kind::Display => "PreventUserIdleDisplaySleep",
        }
    }
}

/// An active power assertion. Sleep is prevented until this is dropped.
pub struct Assertion {
    id: IOPMAssertionID,
}

impl Assertion {
    pub fn new(kind: Kind, reason: &str) -> Result<Self, String> {
        let ty = CFString::new(kind.as_cf());
        let name = CFString::new(reason);
        let mut id: IOPMAssertionID = 0;
        // SAFETY: both CFStrings are valid for the duration of the call and `id` is a valid out pointer.
        let rc = unsafe {
            IOPMAssertionCreateWithName(
                ty.as_concrete_TypeRef(),
                K_IOPM_ASSERTION_LEVEL_ON,
                name.as_concrete_TypeRef(),
                &mut id,
            )
        };
        if rc == K_IO_RETURN_SUCCESS {
            Ok(Self { id })
        } else {
            Err(format!(
                "IOPMAssertionCreateWithName failed with IOReturn {rc:#x}"
            ))
        }
    }
}

impl Drop for Assertion {
    fn drop(&mut self) {
        // SAFETY: `id` was returned by a successful IOPMAssertionCreateWithName.
        unsafe {
            IOPMAssertionRelease(self.id);
        }
    }
}
