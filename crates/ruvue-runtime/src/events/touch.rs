//! Contact snapshots. A contact keeps its original DOM target across pointer capture.
use super::{Element, Modifiers, Router};

#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Touch<T = Element> {
    pub identifier: i32,
    pub target: T,
    pub client_x: f64,
    pub client_y: f64,
    pub page_x: f64,
    pub page_y: f64,
    pub screen_x: f64,
    pub screen_y: f64,
    pub force: f32,
}
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TouchData<T = Element> {
    pub touches: Vec<Touch<T>>,
    pub target_touches: Vec<Touch<T>>,
    pub changed_touches: Vec<Touch<T>>,
    #[serde(flatten)]
    pub modifiers: Modifiers,
}
impl<T> Default for TouchData<T> {
    fn default() -> Self {
        Self {
            touches: vec![],
            target_touches: vec![],
            changed_touches: vec![],
            modifiers: Modifiers::default(),
        }
    }
}
impl TouchData {
    pub(crate) fn project<T>(&self, target: impl Fn(Element) -> T) -> TouchData<T> {
        let list = |items: &[Touch]| {
            items
                .iter()
                .map(|t| Touch {
                    target: target(t.target),
                    identifier: t.identifier,
                    client_x: t.client_x,
                    client_y: t.client_y,
                    page_x: t.page_x,
                    page_y: t.page_y,
                    screen_x: t.screen_x,
                    screen_y: t.screen_y,
                    force: t.force,
                })
                .collect()
        };
        TouchData {
            touches: list(&self.touches),
            target_touches: list(&self.target_touches),
            changed_touches: list(&self.changed_touches),
            modifiers: self.modifiers,
        }
    }
    #[doc(hidden)]
    pub fn script_json(&self, router: &Router) -> String {
        // Decimal strings preserve 64-bit mount identity, including duplicate HTML IDs.
        let nodes = router.nodes.borrow();
        let data = self.project(|el| {
            nodes
                .get(&el)
                .and_then(|n| n.instance)
                .map(|id| id.to_string())
        });
        serde_json::to_string(&data).expect("serializable touch snapshot")
    }
}
