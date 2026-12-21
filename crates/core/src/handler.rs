// ============================================================================
// Inventory-based handler registration system
// ============================================================================

/// A handler registry entry collected at compile time via `inventory`.
/// Each entry knows how to register its handler for a specific (Element, Message) pair.
pub struct HandlerRegistryEntry {
    /// TypeId of the element type this handler is for
    pub element_type_id: fn() -> std::any::TypeId,
    /// Erase the whole lock so registration never has to lock or cast its contents.
    pub register_fn: fn(std::sync::Arc<dyn std::any::Any + Send + Sync>),
}

inventory::collect!(HandlerRegistryEntry);

/// Register all handlers for a given element instance using the inventory.
/// This is called from the generated `into_object()` method.
pub fn register_handlers_for_instance<T: 'static + Send + Sync>(
    instance: &std::sync::Arc<crate::HandlerMutex<T>>,
) {
    let target_type_id = std::any::TypeId::of::<T>();
    for entry in inventory::iter::<HandlerRegistryEntry> {
        if (entry.element_type_id)() == target_type_id {
            (entry.register_fn)(instance.clone());
        }
    }
}

/// Check if there are any registered handlers for a given element type.
pub fn has_registered_handlers<T: 'static>() -> bool {
    let target_type_id = std::any::TypeId::of::<T>();
    for entry in inventory::iter::<HandlerRegistryEntry> {
        if (entry.element_type_id)() == target_type_id {
            return true;
        }
    }
    false
}
