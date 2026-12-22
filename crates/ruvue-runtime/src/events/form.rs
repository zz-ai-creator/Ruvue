use super::{Data, Element, Error, Event, Kind, Router};
use std::{cell::RefCell, rc::Rc};

/// Ordered string entries for the supported native form controls.
/// Clones refer to the same list, as do all listeners of one formdata event.
#[derive(Clone, Default)]
pub struct FormData(Rc<RefCell<Vec<(String, String)>>>);

impl std::fmt::Debug for FormData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormData")
            .field("len", &self.0.borrow().len())
            .finish_non_exhaustive()
    }
}

impl FormData {
    pub(super) fn replace_entries(&self, entries: Vec<(String, String)>) {
        self.0.replace(entries);
    }

    #[doc(hidden)]
    pub fn from_event_json(value: &str) -> crate::Result<Self> {
        serde_json::from_str(value)
            .map(|entries| Self(Rc::new(RefCell::new(entries))))
            .map_err(|_| crate::Error::Type("Invalid form data".into()))
    }
    #[doc(hidden)]
    pub fn event_json(&self) -> String {
        serde_json::to_string(&*self.0.borrow()).expect("string pairs serialize")
    }
    pub fn append(&self, name: impl Into<String>, value: impl Into<String>) {
        let pair = (name.into(), value.into());
        self.0.borrow_mut().push(pair);
    }
    pub fn delete(&self, name: &str) {
        self.0.borrow_mut().retain(|(key, _)| key != name);
    }
    pub fn get(&self, name: &str) -> Option<String> {
        self.0
            .borrow()
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    }
    pub fn get_all(&self, name: &str) -> Vec<String> {
        self.0
            .borrow()
            .iter()
            .filter(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
            .collect()
    }
    pub fn has(&self, name: &str) -> bool {
        self.0.borrow().iter().any(|(key, _)| key == name)
    }
    /// Replace the first occurrence in place and remove later duplicates.
    pub fn set(&self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let mut value = Some(value.into());
        let mut entries = self.0.borrow_mut();
        entries.retain_mut(|(key, old)| {
            if *key != name {
                return true;
            }
            if let Some(new) = value.take() {
                *old = new;
                true
            } else {
                false
            }
        });
        if let Some(new) = value {
            entries.push((name, new))
        }
    }
    /// Snapshot for the submission consumer without retaining a dispatch borrow.
    pub fn entries(&self) -> Vec<(String, String)> {
        self.0.borrow().clone()
    }
}

struct Construction<'a>(&'a Router, Element);
impl Drop for Construction<'_> {
    fn drop(&mut self) {
        self.0.constructing.borrow_mut().remove(&self.1);
    }
}

impl Router {
    /// Complete construction of a form's successful string entries. The caller
    /// supplies live values in document order after validation and submit.
    pub fn construct_form_data(
        &self,
        form: Element,
        entries: impl IntoIterator<Item = (String, String)>,
    ) -> Result<FormData, Error> {
        if !self.mounted(form) {
            return Err(Error::Unmounted);
        }
        if !self.constructing.borrow_mut().insert(form) {
            return Err(Error::Reentrant);
        }
        let _guard = Construction(self, form);
        let data = FormData(Rc::new(RefCell::new(entries.into_iter().collect())));
        let event = Event::new(Kind::Formdata, Data::FormData(data.clone()), true, false)?;
        self.dispatch(form, &event)?;
        Ok(data)
    }
}
