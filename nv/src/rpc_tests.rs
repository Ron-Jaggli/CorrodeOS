//! `GSP_SET_SYSTEM_INFO` and `SET_REGISTRY` as bytes: layouts and function
//! numbers against OpenRM's headers, the values Nova sets, and both carried
//! through the message queue to a loopback GSP. Encoding only.

use crate::c_layout;
use crate::msgq::{self, Endpoint, Side};
use crate::rpc::{self, registry, system_info, Error, SystemInfo, NOVA_REGISTRY};

fn headers() -> Option<String> {
    let mut text = String::new();
    for file in [
        "src/common/sdk/nvidia/inc/nvstatus.h",
        "src/common/sdk/nvidia/inc/ctrl/ctrl0073/ctrl0073system.h",
        "src/nvidia/inc/kernel/gpu/gpu_acpi_data.h",
        "src/nvidia/generated/g_chipset_nvoc.h",
        "src/nvidia/inc/kernel/gpu/gsp/gsp_static_config.h",
        "src/nvidia/generated/g_os_nvoc.h",
    ] {
        text.push_str(&c_layout::ref_ogkm(file)?);
        text.push('\n');
    }
    Some(text)
}

/// A 3060 Ti somewhere on a bus: made-up addresses, the real ids.
fn ga104() -> SystemInfo {
    SystemInfo {
        bar0: 0xfb00_0000,
        bar1: 0xd000_0000,
        bar3: 0xe000_0000,
        bus_device_function: 0x0100,
        vendor: 0x10de,
        device: 0x2489,
        subsystem_vendor: 0x1458,
        subsystem_device: 0x405b,
        revision: 0xa1,
    }
}

#[test]
fn layouts_and_function_numbers_match_openrm() {
    let Some(text) = headers() else { return };
    let all = c_layout::typedefs(&text).unwrap();
    let info = &all["GspSystemInfo"];
    assert_eq!(info.size, system_info::SIZE);
    for (name, at) in [
        ("gpuPhysAddr", system_info::GPU_PHYS_ADDR),
        ("gpuPhysFbAddr", system_info::GPU_PHYS_FB_ADDR),
        ("gpuPhysInstAddr", system_info::GPU_PHYS_INST_ADDR),
        ("nvDomainBusDeviceFunc", system_info::NV_DOMAIN_BUS_DEVICE_FUNC),
        ("maxUserVa", system_info::MAX_USER_VA),
        ("pciConfigMirrorBase", system_info::PCI_CONFIG_MIRROR_BASE),
        ("pciConfigMirrorSize", system_info::PCI_CONFIG_MIRROR_SIZE),
        ("PCIDeviceID", system_info::PCI_DEVICE_ID),
        ("PCISubDeviceID", system_info::PCI_SUB_DEVICE_ID),
        ("PCIRevisionID", system_info::PCI_REVISION_ID),
        ("bIsPrimary", system_info::B_IS_PRIMARY),
        ("bPreserveVideoMemoryAllocations", system_info::B_PRESERVE_VIDEO_MEMORY_ALLOCATIONS),
    ] {
        assert_eq!(info.offset(name), Some(at), "{name}");
    }
    // The nested structs that decide where the later fields fall.
    assert_eq!(all["BUSINFO"].size, 10);
    assert_eq!(all["ACPI_METHOD_DATA"].size, 676);
    assert_eq!(all["GSP_VF_INFO"].size, 40);

    let entry = &all["PACKED_REGISTRY_ENTRY"];
    assert_eq!(entry.size, registry::ENTRY);
    for (name, at) in [
        ("nameOffset", registry::NAME_OFFSET),
        ("type", registry::TYPE),
        ("data", registry::DATA),
        ("length", registry::LENGTH),
    ] {
        assert_eq!(entry.offset(name), Some(at), "{name}");
    }
    let table = &all["PACKED_REGISTRY_TABLE"];
    assert_eq!(table.size, registry::TABLE_HEADER);
    assert_eq!(table.offset("size"), Some(registry::SIZE));
    assert_eq!(table.offset("numEntries"), Some(registry::NUM_ENTRIES));
    assert_eq!(table.offset("entries"), Some(registry::TABLE_HEADER));

    // `X(RM, NAME, number)` in rpc_global_enums.h.
    let enums = c_layout::ref_ogkm("src/nvidia/inc/kernel/vgpu/rpc_global_enums.h").unwrap();
    let number = |name: &str| {
        enums.lines().find_map(|line| {
            let inner = line.trim().strip_prefix("X(RM,")?.trim();
            let (n, rest) = inner.split_once(',')?;
            (n.trim() == name).then(|| rest.trim().trim_end_matches(')').trim().parse::<u32>().ok())?
        })
    };
    assert_eq!(number("GSP_SET_SYSTEM_INFO"), Some(rpc::FUNCTION_GSP_SET_SYSTEM_INFO));
    assert_eq!(number("SET_REGISTRY"), Some(rpc::FUNCTION_SET_REGISTRY));
    eprintln!(
        "GspSystemInfo {} bytes, PACKED_REGISTRY_ENTRY {}, PACKED_REGISTRY_TABLE {}; functions 72 and 73: as ref-ogkm's headers give",
        info.size, entry.size, table.size
    );
}

#[test]
fn system_info_carries_what_nova_sets_and_zero_elsewhere() {
    let mut out = [0xaau8; 1024];
    assert_eq!(ga104().encode(&mut out), Ok(928));
    let u64_at = |at: usize| u64::from_le_bytes(out[at..at + 8].try_into().unwrap());
    let u32_at = |at: usize| u32::from_le_bytes(out[at..at + 4].try_into().unwrap());
    assert_eq!(u64_at(0), 0xfb00_0000);
    assert_eq!(u64_at(8), 0xd000_0000);
    assert_eq!(u64_at(16), 0xe000_0000);
    assert_eq!(u64_at(32), 0x0100);
    assert_eq!(u64_at(72), 0x7fff_ffff_f000);
    assert_eq!((u32_at(80), u32_at(84)), (0x8_8000, 0x1000));
    assert_eq!(u32_at(88), 0x2489_10de);
    assert_eq!(u32_at(92), 0x405b_1458);
    assert_eq!(u32_at(96), 0xa1);
    let set = [0..24, 32..40, 72..100];
    for (i, byte) in out[..928].iter().enumerate() {
        if !set.iter().any(|r| r.contains(&i)) {
            assert_eq!(*byte, 0, "byte {i}");
        }
    }
    // Past the payload: untouched.
    assert!(out[928..].iter().all(|b| *b == 0xaa));
    for len in [0, 1, 927] {
        assert_eq!(ga104().encode(&mut vec![0; len]), Err(Error::BufferTooSmall(928)));
    }
}

#[test]
fn nova_s_registry_packs_as_openrm_packs_one() {
    let mut out = [0u8; 256];
    let len = rpc::encode_registry(&NOVA_REGISTRY, &mut out).unwrap();
    // 8 of table, 3 x 16 of entries, then "RMSecBusResetEnable\0" (20),
    // "RMForcePcieConfigSave\0" (22), "RMDevidCheckIgnore\0" (19).
    assert_eq!(len, 8 + 48 + 20 + 22 + 19);
    let u32_at = |at: usize| u32::from_le_bytes(out[at..at + 4].try_into().unwrap());
    // size: the whole table, header included (OpenRM; Nova leaves the
    // header out); three entries.
    assert_eq!((u32_at(0), u32_at(4)), (117, 3));
    let names = [56, 76, 98];
    for (i, (key, value)) in NOVA_REGISTRY.iter().enumerate() {
        let entry = 8 + 16 * i;
        assert_eq!(u32_at(entry), names[i]);
        assert_eq!(out[entry + 4], 1, "DWORD");
        assert_eq!(&out[entry + 5..entry + 8], &[0, 0, 0]);
        assert_eq!(u32_at(entry + 8), *value);
        // length 4 for a DWORD (OpenRM; Nova writes 0).
        assert_eq!(u32_at(entry + 12), 4);
        let at = names[i] as usize;
        assert_eq!(&out[at..at + key.len()], key.as_bytes());
        assert_eq!(out[at + key.len()], 0);
    }
    assert_eq!(rpc::registry_len(&NOVA_REGISTRY), 117);
}

#[test]
fn registry_errors() {
    for len in 0..117 {
        assert_eq!(
            rpc::encode_registry(&NOVA_REGISTRY, &mut vec![0; len]),
            Err(Error::BufferTooSmall(117))
        );
    }
    assert_eq!(rpc::encode_registry(&[("", 1)], &mut [0; 64]), Err(Error::BadKey));
    assert_eq!(rpc::encode_registry(&[("A\0B", 1)], &mut [0; 64]), Err(Error::BadKey));
    // No entries: a table header saying 8 bytes, none.
    let mut out = [0xffu8; 8];
    assert_eq!(rpc::encode_registry(&[], &mut out), Ok(8));
    assert_eq!(out, [8, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn both_go_down_the_command_queue_to_a_loopback_gsp_intact() {
    let mut mem = vec![0u8; msgq::SHARED_LEN];
    msgq::init(&mut mem, 0x1_0070_0000).unwrap();
    msgq::init_gsp_side(&mut mem).unwrap();
    let mut driver = Endpoint::new(Side::Driver);
    let mut gsp = Endpoint::new(Side::Gsp);

    let mut info = [0u8; 928];
    ga104().encode(&mut info).unwrap();
    let mut table = [0u8; 117];
    rpc::encode_registry(&NOVA_REGISTRY, &mut table).unwrap();
    // In Nova's order: system info, then the registry.
    assert_eq!(driver.send(&mut mem, rpc::FUNCTION_GSP_SET_SYSTEM_INFO, &info), Ok(1));
    assert_eq!(driver.send(&mut mem, rpc::FUNCTION_SET_REGISTRY, &table), Ok(1));

    let mut got = vec![0u8; msgq::PAYLOAD_MAX];
    let first = gsp.receive(&mut mem, &mut got).unwrap();
    assert_eq!((first.function, first.sequence, first.len), (72, 0, 928));
    assert_eq!(&got[..928], &info[..]);
    let second = gsp.receive(&mut mem, &mut got).unwrap();
    assert_eq!((second.function, second.sequence, second.len), (73, 1, 117));
    assert_eq!(&got[..117], &table[..]);
}
