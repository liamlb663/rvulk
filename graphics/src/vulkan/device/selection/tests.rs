use super::*;

#[test]
fn monolithic_family_yields_all_queues() {
    // Family 0: GRAPHICS | COMPUTE | TRANSFER | SPARSE_BINDING

    let families_vk = vec![
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::GRAPHICS
                | vk::QueueFlags::COMPUTE
                | vk::QueueFlags::TRANSFER
                | vk::QueueFlags::SPARSE_BINDING,
            queue_count: 3,
            ..Default::default()
        }
    ];

    let families = queue_families_to_internal_type(&families_vk);
    let queues = get_queues(&families);

    assert!(queues.graphics.is_some(), "Graphics queue should exist");
    assert!(queues.transfer.is_some(), "Transfer queue should reuse graphics family");
    assert!(queues.compute.is_some(), "Compute queue should reuse graphics family");

    // All should share the same index in this monolithic case
    let g_index = queues.graphics.as_ref().unwrap().index;
    assert_eq!(queues.transfer.as_ref().unwrap().index, g_index);
    assert_eq!(queues.compute.as_ref().unwrap().index, g_index);
}

#[test]
fn monolithic_family_yields_graphics_and_one_queue() {
    // Family 0: GRAPHICS | COMPUTE | TRANSFER | SPARSE_BINDING

    let families_vk = vec![
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::GRAPHICS
                | vk::QueueFlags::COMPUTE
                | vk::QueueFlags::TRANSFER
                | vk::QueueFlags::SPARSE_BINDING,
            queue_count: 2,
            ..Default::default()
        }
    ];

    let families = queue_families_to_internal_type(&families_vk);
    let queues = get_queues(&families);

    assert!(queues.graphics.is_some(), "Graphics queue should exist");
    assert!(queues.transfer.is_some(), "Transfer queue should reuse graphics family");
    assert!(queues.compute.is_none(), "Compute queue should be none");

    // All should share the same index in this monolithic case
    let g_index = queues.graphics.as_ref().unwrap().index;
    assert_eq!(queues.transfer.as_ref().unwrap().index, g_index);
}

#[test]
fn monolithic_family_yields_graphics_queue() {
    // Family 0: GRAPHICS | COMPUTE | TRANSFER | SPARSE_BINDING

    let families_vk = vec![
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::GRAPHICS
                | vk::QueueFlags::COMPUTE
                | vk::QueueFlags::TRANSFER
                | vk::QueueFlags::SPARSE_BINDING,
            queue_count: 1,
            ..Default::default()
        }
    ];

    let families = queue_families_to_internal_type(&families_vk);
    let queues = get_queues(&families);

    assert!(queues.graphics.is_some(), "Graphics queue should exist");
    assert!(queues.transfer.is_none(), "Transfer queue should be none");
    assert!(queues.compute.is_none(), "Compute queue should be none");
}

#[test]
fn prefers_dedicated_transfer_family() {
    // Family 0: GRAPHICS | COMPUTE | TRANSFER
    // Family 1: TRANSFER

    let families_vk = vec![
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::GRAPHICS
                | vk::QueueFlags::COMPUTE
                | vk::QueueFlags::TRANSFER,
            queue_count: 2,
            ..Default::default()
        },
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::TRANSFER,
            queue_count: 1,
            ..Default::default()
        }
    ];

    let families = queue_families_to_internal_type(&families_vk);
    let queues = get_queues(&families);

    assert!(queues.graphics.is_some());
    assert!(queues.transfer.is_some());

    assert_ne!(
        queues.graphics.as_ref().unwrap().index,
        queues.transfer.as_ref().unwrap().index,
        "Should prefer the dedicated transfer queue"
    );

    assert_eq!(
        queues.transfer.as_ref().unwrap().index,
        1,
        "Should prefer the dedicated transfer queue"
    );
}

#[test]
fn rejects_device_with_no_graphics_queue() {
    // Family 0: COMPUTE | TRANSFER

    let families_vk = vec![
        vk::QueueFamilyProperties {
            queue_flags: vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER,
            queue_count: 2,
            ..Default::default()
        }
    ];

    let families = queue_families_to_internal_type(&families_vk);
    let queues = get_queues(&families);

    assert!(
        queues.graphics.is_none(),
        "Should not select any graphics queue when none exist"
    );
    assert!(queues.transfer.is_none(), "Transfer should not be assigned without graphics");
    assert!(queues.compute.is_none(), "Compute should not be assigned without graphics");
}

