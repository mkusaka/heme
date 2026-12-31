//! Downstream consumer of the generated public plugin API. No host I/O.
#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex};
use switchblade_plugin::{Error, ErrorKind, STORE, Store, StoreOp, store};

struct Layer {
    revision: u64,
    writes: Mutex<Vec<StoreOp>>,
}

fn layer(revision: u64) -> Arc<Layer> {
    Arc::new(Layer {
        revision,
        writes: Mutex::new(Vec::new()),
    })
}

impl Store for Layer {
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>, Error> {
        match key {
            "empty" => Ok(None),
            "bad" => Ok(Some(vec![0xff])),
            "denied" => Err(Error {
                kind: ErrorKind::Denied,
                detail: "read".into(),
            }),
            _ => Ok(Some(self.revision.to_string().into_bytes())),
        }
    }

    fn commit(&self, ops: &Vec<StoreOp>, expect_rev: Option<u64>) -> Result<u64, Error> {
        assert_eq!(expect_rev, None);
        assert_eq!(ops.len(), 1);
        if ops[0].key.as_str() == "denied" {
            return Err(Error {
                kind: ErrorKind::Denied,
                detail: "write".into(),
            });
        }
        self.writes.lock().unwrap().extend_from_slice(ops);
        Ok(self.revision)
    }
}

#[test]
fn helpers_forward_once_including_nested_text_and_delete() {
    let memory = layer(42);
    let _guard = STORE.provide(memory.clone());
    let write = store::set_text;
    assert_eq!(write("key", "東京"), Ok(42));
    assert_eq!(store::delete("key"), Ok(42));
    let writes = memory.writes.lock().unwrap();
    assert_eq!(writes.len(), 2);
    assert!(writes.iter().all(|op| op.key.as_str() == "key"));
    assert_eq!(writes[0].value.as_deref(), Some("東京".as_bytes()));
    assert_eq!(writes[1].value, None);
}

#[test]
fn helpers_use_the_innermost_layer_and_propagate_failures() {
    assert!(STORE.active().is_none());
    let _outer = STORE.provide(layer(10));
    assert_eq!(store::get_text("key").unwrap().unwrap().as_str(), "10");
    {
        let _inner = STORE.provide(layer(20));
        assert_eq!(store::get_text("key").unwrap().unwrap().as_str(), "20");
        assert_eq!(store::get_text("empty"), Ok(None));
        assert_eq!(store::get_text("bad").unwrap().unwrap().as_str(), "�");
        let read = store::get_text("denied").unwrap_err();
        assert_eq!(read.kind, ErrorKind::Denied);
        assert_eq!(read.detail.as_str(), "read");
        let write = store::set_text("denied", "value").unwrap_err();
        assert_eq!(write.kind, ErrorKind::Denied);
        assert_eq!(write.detail.as_str(), "write");
    }
    assert_eq!(store::get_text("key").unwrap().unwrap().as_str(), "10");
}
