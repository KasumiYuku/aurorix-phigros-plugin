use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use arc_swap::{ArcSwap, Guard};
use tokio::sync::OnceCell;

use crate::domain::catalog::Catalog;
use crate::entity_index::EntityIndex;

pub struct CatalogBundle {
    pub catalog: Arc<Catalog>,
    pub entities: Arc<EntityIndex>,
    pub version: u64,
    pub built_at: Instant,
}

impl CatalogBundle {
    fn of(catalog: Catalog, version: u64) -> Self {
        let catalog = Arc::new(catalog);
        let entities = catalog.entities();
        Self {
            catalog,
            entities,
            version,
            built_at: Instant::now(),
        }
    }
}

pub struct CatalogSnapshot {
    current: ArcSwap<CatalogBundle>,
    generations: AtomicU64,
}

impl CatalogSnapshot {
    pub fn new(catalog: Catalog) -> Self {
        Self {
            current: ArcSwap::from_pointee(CatalogBundle::of(catalog, 1)),
            generations: AtomicU64::new(1),
        }
    }

    pub fn bundle(&self) -> Guard<Arc<CatalogBundle>> {
        self.current.load()
    }

    pub fn owned(&self) -> Arc<CatalogBundle> {
        self.current.load_full()
    }

    pub fn store(&self, catalog: Catalog) -> u64 {
        let version = self.generations.fetch_add(1, Ordering::AcqRel) + 1;
        self.current
            .store(Arc::new(CatalogBundle::of(catalog, version)));
        version
    }
}

pub struct LazyCatalog {
    path: PathBuf,
    hot: OnceCell<ArcSwap<CatalogBundle>>,
    openings: Arc<AtomicU64>,
    generations: AtomicU64,
}

impl LazyCatalog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            hot: OnceCell::new(),
            openings: Arc::new(AtomicU64::new(0)),
            generations: AtomicU64::new(0),
        }
    }

    pub async fn bundle(&self) -> Result<Arc<CatalogBundle>, String> {
        let hot = self.ready().await?;
        Ok(hot.load_full())
    }

    pub fn current(&self) -> Option<Arc<CatalogBundle>> {
        self.hot.get().map(|hot| hot.load_full())
    }

    #[doc(hidden)]
    pub fn open_count(&self) -> u64 {
        self.openings.load(Ordering::SeqCst)
    }

    pub async fn reload(&self) -> Result<u64, String> {
        let catalog = self.build().await?;
        let version = self.next_version();
        let bundle = Arc::new(CatalogBundle::of(catalog, version));
        let hot = self
            .hot
            .get_or_try_init(|| async { Ok::<_, String>(ArcSwap::from(Arc::clone(&bundle))) })
            .await?;
        hot.store(bundle);
        Ok(version)
    }

    async fn ready(&self) -> Result<&ArcSwap<CatalogBundle>, String> {
        self.hot
            .get_or_try_init(|| async {
                let catalog = self.build().await?;
                let version = self.next_version();
                Ok::<_, String>(ArcSwap::from(Arc::new(CatalogBundle::of(catalog, version))))
            })
            .await
    }

    async fn build(&self) -> Result<Catalog, String> {
        let path = self.path.clone();
        let openings = Arc::clone(&self.openings);
        let opened = tokio::task::spawn_blocking(move || {
            openings.fetch_add(1, Ordering::SeqCst);
            Catalog::open(&path)
        })
        .await
        .map_err(|error| format!("曲库读取任务失败：{error}"))?;
        opened.map_err(|error| format!("曲库重载失败 {}：{error}", self.path.display()))
    }

    fn next_version(&self) -> u64 {
        self.generations.fetch_add(1, Ordering::AcqRel) + 1
    }
}
