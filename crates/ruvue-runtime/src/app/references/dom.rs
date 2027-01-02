use super::*;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SelectionDirection {
    Forward,
    Backward,
    None,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct WebEnvironment {
    pub focused: bool,
    pub hidden: Option<bool>,
    pub scale: f64,
}
pub struct HtmlCollection(Element);
pub struct DomTokenList(Element);
impl HtmlCollection {
    pub fn iter(&self) -> std::vec::IntoIter<Element> {
        self.0
            .host
            .find(self.0.instance, WebOp::Children)
            .unwrap_or_default()
            .into_iter()
    }
    pub fn len(&self) -> usize {
        if let WebValue::Number(n) = self.0.call(WebOp::ChildCount) {
            n as usize
        } else {
            0
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn named_item(&self, name: &str) -> Option<Element> {
        if name.is_empty() {
            return None;
        }
        self.0
            .host
            .find(self.0.instance, WebOp::NamedItem(name.into()))
            .ok()?
            .pop()
    }
    pub fn item(&self, index: usize) -> Option<Element> {
        self.0
            .host
            .find(self.0.instance, WebOp::ChildAt(index))
            .ok()?
            .pop()
    }
}
impl DomTokenList {
    pub fn add(&self, token: &str) -> Result<(), WebError> {
        self.toggle(token, Some(true)).map(drop)
    }
    pub fn remove(&self, token: &str) -> Result<(), WebError> {
        self.toggle(token, Some(false)).map(drop)
    }
    pub fn toggle(&self, token: &str, force: Option<bool>) -> Result<bool, WebError> {
        if token.is_empty() {
            return Err(WebError::SyntaxError);
        }
        if token.bytes().any(|b| b.is_ascii_whitespace()) {
            return Err(WebError::InvalidCharacterError);
        }
        match self.0.call(WebOp::ToggleClass(token.into(), force)) {
            WebValue::Bool(value) => Ok(value),
            WebValue::Failure(error) => Err(error),
            _ => Err(WebError::Disconnected),
        }
    }

    pub fn value(&self) -> String {
        self.iter().collect::<Vec<_>>().join(" ")
    }
    pub fn iter(&self) -> std::vec::IntoIter<String> {
        match self.0.call(WebOp::Classes) {
            WebValue::Classes(v) => v,
            _ => vec![],
        }
        .into_iter()
    }
    pub fn len(&self) -> usize {
        self.iter().len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn item(&self, index: usize) -> Option<String> {
        self.iter().nth(index)
    }
    pub fn contains(&self, name: &str) -> bool {
        self.iter().any(|s| s == name)
    }
}
impl Element {
    pub fn set_pointer_capture(&self, id: i32) -> bool {
        self.test(WebOp::SetPointerCapture(id))
    }
    pub fn release_pointer_capture(&self, id: i32) -> bool {
        self.test(WebOp::ReleasePointerCapture(id))
    }
    pub fn has_pointer_capture(&self, id: i32) -> bool {
        self.test(WebOp::HasPointerCapture(id))
    }
    /// CSSOM View scrolling area width in whole CSS pixels.
    pub fn scroll_width(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::ScrollWidth) {
            Some(n as u32)
        } else {
            None
        }
    }
    /// CSSOM View scrolling area height in whole CSS pixels.
    pub fn scroll_height(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::ScrollHeight) {
            Some(n as u32)
        } else {
            None
        }
    }
    pub fn client_width(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::ClientWidth) {
            Some(n as u32)
        } else {
            None
        }
    }
    pub fn client_height(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::ClientHeight) {
            Some(n as u32)
        } else {
            None
        }
    }
    pub fn offset_width(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::OffsetWidth) {
            Some(n as u32)
        } else {
            None
        }
    }
    pub fn offset_height(&self) -> Option<u32> {
        if let WebValue::Number(n) = self.call(WebOp::OffsetHeight) {
            Some(n as u32)
        } else {
            None
        }
    }
    pub fn set_scroll_top(&self, y: f64) -> bool {
        self.scroll_to(ScrollOptions {
            top: Some(y),
            ..Default::default()
        })
    }
    pub fn set_scroll_left(&self, x: f64) -> bool {
        self.scroll_to(ScrollOptions {
            left: Some(x),
            ..Default::default()
        })
    }

    pub(super) fn string(&self, op: WebOp) -> Option<String> {
        if let WebValue::Text(s) = self.call(op) {
            Some(s)
        } else {
            None
        }
    }
    pub fn children(&self) -> HtmlCollection {
        HtmlCollection(self.clone())
    }
    pub fn style(&self) -> CssStyleDeclaration {
        CssStyleDeclaration(self.clone())
    }
    pub fn class_list(&self) -> DomTokenList {
        DomTokenList(self.clone())
    }
    pub fn child_element_count(&self) -> usize {
        self.children().len()
    }
    pub fn first_element_child(&self) -> Option<Self> {
        self.children().item(0)
    }
    pub fn last_element_child(&self) -> Option<Self> {
        self.host.find(self.instance, WebOp::LastChild).ok()?.pop()
    }
    pub fn previous_element_sibling(&self) -> Option<Self> {
        self.host.find(self.instance, WebOp::Previous).ok()?.pop()
    }
    pub fn next_element_sibling(&self) -> Option<Self> {
        self.host.find(self.instance, WebOp::Next).ok()?.pop()
    }
    pub fn is_same_node(&self, other: &Self) -> bool {
        self.instance == other.instance && Arc::ptr_eq(&self.host.0, &other.host.0)
    }
    pub fn contains(&self, other: &Self) -> bool {
        self.is_same_node(other)
            || (Arc::ptr_eq(&self.host.0, &other.host.0)
                && self.test(WebOp::Contains(other.instance)))
    }
    pub fn owner_document(&self) -> Document {
        self.host.document()
    }
    pub fn node_type(&self) -> u16 {
        1
    }
    pub fn text_content(&self) -> String {
        self.string(WebOp::TextContent).unwrap_or_default()
    }
    pub fn local_name(&self) -> Option<String> {
        self.string(WebOp::LocalName)
    }
    pub fn tag_name(&self) -> Option<String> {
        self.local_name().map(|s| s.to_ascii_uppercase())
    }
    pub fn node_name(&self) -> Option<String> {
        self.tag_name()
    }
    pub fn aria_value_now(&self) -> Option<String> {
        self.get_attribute("aria-valuenow")
    }
    /// Reflect aria-valuenow on a spin editor without committing its text.
    pub fn set_aria_value_now(&self, value: Option<&str>) -> bool {
        self.test(WebOp::SetAriaValueNow(value.map(str::to_owned)))
    }
    pub fn get_attribute(&self, name: &str) -> Option<String> {
        self.string(WebOp::Attribute(name.to_ascii_lowercase()))
    }
    pub fn has_attribute(&self, name: &str) -> bool {
        self.get_attribute(name).is_some()
    }
    pub fn id(&self) -> String {
        self.get_attribute("id").unwrap_or_default()
    }
    pub fn class_name(&self) -> String {
        self.get_attribute("class").unwrap_or_default()
    }
    pub fn value(&self) -> Option<String> {
        self.string(WebOp::Value)
    }
    /// Assign the displayed text without dispatching input or change.
    /// An exact echo keeps composition and selection. Returns false for
    /// disconnected nodes, protected fields and unsupported editors.
    /// Assignment to an editor inside its own beforeinput, compositionstart
    /// or compositionupdate is rejected while the edit is pending. Writes
    /// are limited to 1 MiB of UTF-8. Synchronous listeners can queue up to
    /// 256 changes totaling 1 MiB before returning control to the host.
    pub fn set_value(&self, value: &str) -> bool {
        value.len() <= 1_048_576 && self.test(WebOp::SetValue(value.to_owned()))
    }
    pub fn placeholder(&self) -> Option<String> {
        self.string(WebOp::Placeholder)
    }
    pub fn checked(&self) -> Option<bool> {
        if let WebValue::Bool(b) = self.call(WebOp::Checked) {
            Some(b)
        } else {
            None
        }
    }
    pub fn indeterminate(&self) -> Option<bool> {
        if let WebValue::Bool(b) = self.call(WebOp::Indeterminate) {
            Some(b)
        } else {
            None
        }
    }
    pub fn required(&self) -> bool {
        self.test(WebOp::Required)
    }
    pub fn disabled(&self) -> bool {
        self.test(WebOp::Disabled)
    }
    pub fn text_length(&self) -> Option<usize> {
        if let WebValue::Number(n) = self.call(WebOp::TextLength) {
            Some(n as usize)
        } else {
            None
        }
    }
    pub fn selection_direction(&self) -> Option<SelectionDirection> {
        if let WebValue::Direction(d) = self.call(WebOp::Direction) {
            Some(d)
        } else {
            None
        }
    }
}
#[derive(Clone)]
pub struct Window(pub(super) Host);
impl Document {
    pub fn default_view(&self) -> Window {
        Window(self.0.clone())
    }
    pub fn has_focus(&self) -> Option<bool> {
        Some(self.0.web_environment()?.focused)
    }
    pub fn hidden(&self) -> Option<bool> {
        self.0.web_environment()?.hidden
    }
    pub fn visibility_state(&self) -> Option<&'static str> {
        Some(if self.hidden()? { "hidden" } else { "visible" })
    }
}
#[derive(Clone, Copy)]
pub(crate) struct TimeOrigin(std::time::Instant, pub(crate) f64);
impl Default for TimeOrigin {
    fn default() -> Self {
        Self(
            std::time::Instant::now(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64()
                * 1000.,
        )
    }
}
impl TimeOrigin {
    pub(crate) fn elapsed_at(self, t: std::time::Instant) -> f64 {
        t.saturating_duration_since(self.0).as_secs_f64() * 1000.
    }
}
impl Host {
    #[doc(hidden)]
    pub fn frame_timestamp(&self, t: std::time::Instant) -> f64 {
        self.0.lock().unwrap().origin.elapsed_at(t)
    }
}
impl Window {
    pub(super) fn host(&self) -> &Host {
        &self.0
    }
    pub fn performance_now(&self) -> f64 {
        self.0.frame_timestamp(std::time::Instant::now())
    }

    fn dimension(&self, op: WebOp) -> Option<f64> {
        if let WebValue::Number(n) = self.0.invoke(0, op) {
            Some(n)
        } else {
            None
        }
    }
    pub fn inner_width(&self) -> Option<f64> {
        self.dimension(WebOp::Width)
    }
    pub fn inner_height(&self) -> Option<f64> {
        self.dimension(WebOp::Height)
    }
    pub fn environment(&self) -> Option<WebEnvironment> {
        self.0.web_environment()
    }
    pub fn device_pixel_ratio(&self) -> Option<f64> {
        Some(self.environment()?.scale)
    }
}

/// Live inline declaration on the originating mount. See the Lite contract for writable properties.
#[derive(Clone)]
pub struct CssStyleDeclaration(Element);
impl CssStyleDeclaration {
    fn opacity(&self, write: Option<(String, bool)>, priority: bool) -> Result<String, WebError> {
        match self.0.call(WebOp::InlineOpacity(write, priority)) {
            WebValue::Text(value) => Ok(value),
            WebValue::Failure(error) => Err(error),
            _ => Err(WebError::Disconnected),
        }
    }
    pub fn get_property_value(&self, property: &str) -> Result<String, WebError> {
        if !property.eq_ignore_ascii_case("opacity") {
            return Err(WebError::NotSupportedError);
        }
        self.opacity(None, false)
    }
    pub fn get_property_priority(&self, property: &str) -> Result<String, WebError> {
        if !property.eq_ignore_ascii_case("opacity") {
            return Err(WebError::NotSupportedError);
        }
        self.opacity(None, true)
    }
    pub fn set_property(
        &self,
        property: &str,
        value: &str,
        priority: &str,
    ) -> Result<(), WebError> {
        if !property.eq_ignore_ascii_case("opacity") {
            return Err(WebError::NotSupportedError);
        }
        if value.is_empty() {
            return self.remove_property(property).map(drop);
        }
        let important = priority.eq_ignore_ascii_case("important");
        if !priority.is_empty() && !important {
            return Ok(());
        }
        self.opacity(Some((value.into(), important)), false)
            .map(drop)
    }
    pub fn remove_property(&self, property: &str) -> Result<String, WebError> {
        if !property.eq_ignore_ascii_case("opacity") {
            return Err(WebError::NotSupportedError);
        }
        self.opacity(Some((String::new(), false)), false)
    }
}

#[cfg(test)]
mod tests;
