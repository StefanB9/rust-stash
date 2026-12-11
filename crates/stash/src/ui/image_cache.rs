//! An image cache that forgets the least recently drawn images, so browsing
//! a large library does not keep every decoded thumbnail in memory.

use std::{collections::HashMap, sync::Arc};

use gpui::{
    App, Context, ImageCache, ImageCacheError, ImageCacheItem, RenderImage, Resource, Window,
};

use crate::recency::Recency;

/// Keeps the `capacity` most recently drawn images.
pub struct LruImageCache {
    recency: Recency<u64>,
    items: HashMap<u64, ImageCacheItem>,
}

impl LruImageCache {
    /// A cache of `capacity` images; they are freed with the cache.
    pub fn new(capacity: usize, cx: &mut Context<Self>) -> Self {
        cx.on_release(|cache, cx| {
            for (_, item) in cache.items.drain() {
                if let Some(Ok(image)) = item.get() {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        Self {
            recency: Recency::new(capacity),
            items: HashMap::with_capacity(capacity),
        }
    }
}

impl ImageCache for LruImageCache {
    fn load(
        &mut self,
        resource: &Resource,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        let key = gpui::hash(resource);
        if let Some(evicted) = self.recency.touch(key)
            && let Some(item) = self.items.remove(&evicted)
            && let Some(Ok(image)) = item.get()
        {
            cx.drop_image(image, Some(window));
        }
        self.items
            .entry(key)
            .or_insert_with(|| ImageCacheItem::new(resource, cx))
            .use_image(window)
    }
}
