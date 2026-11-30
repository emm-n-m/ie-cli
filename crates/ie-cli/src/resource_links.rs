use ie_core::{
    CreatureResourceLink, ResRef, ResourceLink, ResourceLinkResolver, ResourceName, ResourceType,
};
use ie_formats::parse_cre_names;
use ie_io::{ResourceLocator, ResourceReader, ResourceSource, TlkResolver};
use std::cell::RefCell;
use std::collections::HashMap;

pub(crate) struct CliResourceLinkResolver<'a> {
    locator: &'a ResourceLocator,
    tlk_resolver: Option<&'a TlkResolver>,
    source: ResourceSource,
    link_cache: RefCell<HashMap<(String, ResourceType), ResourceLink>>,
    creature_cache: RefCell<HashMap<String, CreatureResourceLink>>,
}

impl<'a> CliResourceLinkResolver<'a> {
    pub(crate) fn new(
        locator: &'a ResourceLocator,
        tlk_resolver: Option<&'a TlkResolver>,
        source: ResourceSource,
    ) -> Self {
        Self {
            locator,
            tlk_resolver,
            source,
            link_cache: RefCell::new(HashMap::new()),
            creature_cache: RefCell::new(HashMap::new()),
        }
    }
}

impl ResourceLinkResolver for CliResourceLinkResolver<'_> {
    fn resolve_resource_link(&self, resref: &ResRef, resource_type: ResourceType) -> ResourceLink {
        let key = (resref.as_str().to_string(), resource_type);
        if let Some(cached) = self.link_cache.borrow().get(&key) {
            return cached.clone();
        }

        let resource_name = format!("{}.{}", resref.as_str(), resource_type.as_str());
        let parsed = ResourceName::parse(&resource_name);

        let link = if let Ok(resource) = parsed
            && let Ok(located) = self.locator.locate_with_source(&resource, self.source)
        {
            ResourceLink {
                resref: resref.clone(),
                resource_name,
                resource_type: resource_type.as_str().to_string(),
                exists: true,
                source_kind: Some(located.metadata.source_kind),
                source_path: Some(located.metadata.source_path),
            }
        } else {
            ResourceLink {
                resref: resref.clone(),
                resource_name,
                resource_type: resource_type.as_str().to_string(),
                exists: false,
                source_kind: None,
                source_path: None,
            }
        };

        self.link_cache.borrow_mut().insert(key, link.clone());
        link
    }

    fn resolve_creature_link(&self, resref: &ResRef) -> CreatureResourceLink {
        let key = resref.as_str().to_string();
        if let Some(cached) = self.creature_cache.borrow().get(&key) {
            return cached.clone();
        }

        let link = self.resolve_resource_link(resref, ResourceType::Cre);
        let mut creature_link = CreatureResourceLink {
            link,
            short_name: None,
            long_name: None,
        };

        if creature_link.link.exists
            && let Ok(resource) = ResourceName::parse(&creature_link.link.resource_name)
            && let Ok(bytes) = ResourceReader.read_with_source(self.locator, &resource, self.source)
            && let Ok(names) = parse_cre_names(
                &bytes.bytes,
                self.tlk_resolver.map(|resolver| resolver as _),
            )
        {
            creature_link.short_name = Some(names.short_name);
            creature_link.long_name = Some(names.long_name);
        }

        self.creature_cache
            .borrow_mut()
            .insert(key, creature_link.clone());
        creature_link
    }
}
