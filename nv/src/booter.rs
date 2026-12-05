//! Booter: the heavy-secure program SEC2 runs to put GSP-RM in place.
//!
//! **Written, never run on a card.** Booter-load reads the
//! [`GspFwWprMeta`](crate::wpr) the driver hands it (its address in SEC2's
//! two mailboxes), copies the GSP bootloader and the GSP-RM image into WPR2
//! where the meta says, checks them, and locks WPR2. Before it can run, the
//! driver picks the one of its signatures the chip's fuses accept and
//! patches it into the code -- as FWSEC's is ([`crate::fwsec`]).
//!
//! Sources: Nova v6.18 `firmware/booter.rs` (`BooterFirmware::new`: the
//! load targets, the boot ROM parameters, the signature choice, the boot
//! address) and `falcon/hal/ga102.rs` (the fuse register); the run on SEC2
//! -- reset, load, boot with the meta's address, mailbox 0 must come back
//! zero -- from Nova v6.19 `gsp/boot.rs` (`Gsp::boot`), as v6.18 stops
//! before it. The file format is [`HsFirmware`], stage one's.

use crate::bar::{BarRead, BarWrite};
use crate::falcon::{self, BromParams, Clock, Falcon, LoadImage, LoadTarget};
use crate::firmware::{self, HsFirmware};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Firmware(firmware::Error),
    Falcon(falcon::Error),
    /// An engine mask wider than 16 bits, a ucode id wider than 8, a
    /// signature that would land before the data, or no app 0.
    BadParams,
    /// No signature for the fuse version the chip reports.
    NoSignature,
    /// The buffer for the patched payload is not the payload's size.
    WrongBuffer,
    /// Booter ran and left this in mailbox 0: it refused.
    Refused(u32),
}

impl From<firmware::Error> for Error {
    fn from(error: firmware::Error) -> Error {
        Error::Firmware(error)
    }
}

impl From<falcon::Error> for Error {
    fn from(error: falcon::Error) -> Error {
        Error::Falcon(error)
    }
}

/// A Booter file, parsed, with its load plan for SEC2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Booter<'a> {
    pub hs: HsFirmware<'a>,
    /// App 0's code, to IMEM at 0.
    pub imem: LoadTarget,
    /// The data, to DMEM at 0.
    pub dmem: LoadTarget,
    pub brom: BromParams,
}

impl<'a> Booter<'a> {
    pub fn parse(file: &'a [u8]) -> Result<Booter<'a>, Error> {
        let hs = HsFirmware::parse(file)?;
        let (app_offset, app_len) = hs.app(0).map_err(|_| Error::BadParams)?;
        let brom = BromParams {
            // `pkc_data_offset` counts from the start of the data, where
            // `patch_location` counts from the start of the payload.
            pkc_data_offset: hs.pkc_data_offset().ok_or(Error::BadParams)?,
            engine_id_mask: u16::try_from(hs.engine_id_mask).map_err(|_| Error::BadParams)?,
            ucode_id: u8::try_from(hs.ucode_id).map_err(|_| Error::BadParams)?,
        };
        Ok(Booter {
            hs,
            imem: LoadTarget {
                src_start: app_offset,
                dst_start: 0,
                len: app_len,
            },
            dmem: LoadTarget {
                src_start: hs.os_data_offset,
                dst_start: 0,
                len: hs.os_data_size,
            },
            brom,
        })
    }

    /// The fuse version SEC2's fuses report for this ucode. Reads only.
    pub fn fuse_version(&self, bar: &impl BarRead) -> Result<u32, Error> {
        Ok(falcon::signature_fuse_version(
            bar,
            self.brom.engine_id_mask,
            self.brom.ucode_id,
        )?)
    }

    /// The signature for a chip whose fuses read `fuse`, or `None` for an
    /// unsigned file (nothing to patch).
    pub fn signature(&self, fuse: u32) -> Result<Option<&'a [u8]>, Error> {
        if self.hs.signature_count == 0 {
            return Ok(None);
        }
        self.hs
            .signature_for_fuse(fuse)
            .map(Some)
            .map_err(|_| Error::NoSignature)
    }

    /// Copy the payload into `out` -- exactly its size -- with the
    /// signature for `fuse` patched in at `patch_location`.
    pub fn patch(&self, fuse: u32, out: &mut [u8]) -> Result<(), Error> {
        let payload = self.hs.payload();
        if out.len() != payload.len() {
            return Err(Error::WrongBuffer);
        }
        let signature = self.signature(fuse)?;
        out.copy_from_slice(payload);
        if let Some(signature) = signature {
            let at = self.hs.patch_location as usize;
            out.get_mut(at..at + signature.len())
                .ok_or(Error::Firmware(firmware::Error::OutOfBounds))?
                .copy_from_slice(signature);
        }
        Ok(())
    }

    /// What SEC2's falcon is told to load, with the patched payload at bus
    /// address `dma_base`. The boot address is app 0's start, as in Nova.
    pub fn load_image(&self, dma_base: u64) -> LoadImage {
        LoadImage {
            dma_base,
            size: self.hs.payload().len() as u64,
            imem: self.imem,
            dmem: self.dmem,
            brom: self.brom,
            boot_addr: self.imem.src_start,
        }
    }

    /// Run Booter on SEC2: reset it, load the payload at `dma_base`, and
    /// start it with the `GspFwWprMeta`'s bus address in mailboxes 0 (low)
    /// and 1 (high). Mailbox 0 must come back zero.
    pub fn run(
        &self,
        sec2: &Falcon,
        bar: &mut impl BarWrite,
        clock: &impl Clock,
        dma_base: u64,
        wpr_meta: u64,
    ) -> Result<(), Error> {
        sec2.reset(bar, clock)?;
        sec2.dma_load(bar, clock, &self.load_image(dma_base))?;
        let (mailbox0, _) = sec2.boot(
            bar,
            clock,
            Some(wpr_meta as u32),
            Some((wpr_meta >> 32) as u32),
        )?;
        if mailbox0 != 0 {
            return Err(Error::Refused(mailbox0));
        }
        Ok(())
    }
}
