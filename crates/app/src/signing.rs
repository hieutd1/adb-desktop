use super::*;
use std::sync::Arc;

pub(super) struct SigningForm {
    pub store: Entity<InputState>,
    pub aliases: Vec<String>,
    pub selected: Option<(String, Entity<InputState>)>,
    pub error: Option<String>,
    pub loading: bool,
    lookup: Option<gpui::Task<()>>,
}

impl SigningForm {
    pub fn new(w: &mut Window, cx: &mut Context<Desktop>) -> Self {
        let store = cx.new(|cx| InputState::new(w, cx).masked(true));
        cx.subscribe_in(&store, w, |s, input, event: &InputEvent, _, cx| {
            if *input != s.signing.store {
                return;
            }
            match event {
                InputEvent::Change => s.lookup_aliases(false, cx),
                InputEvent::PressEnter { .. } => s.lookup_aliases(true, cx),
                _ => return,
            }
            cx.notify();
        })
        .detach();
        Self {
            store,
            aliases: vec![],
            selected: None,
            error: None,
            loading: false,
            lookup: None,
        }
    }

    pub fn select(&mut self, name: String, w: &mut Window, cx: &mut Context<Desktop>) {
        if self.selected.as_ref().is_some_and(|(old, _)| old == &name) {
            return;
        }
        let key = cx.new(|cx| InputState::new(w, cx).masked(true));
        self.selected = Some((name, key));
        cx.notify();
    }

    pub fn key(&self, cx: &App) -> std::result::Result<Arc<SigningKey>, Missing> {
        let store = self.store.read(cx).value();
        let selected = self
            .selected
            .as_ref()
            .map(|(alias, field)| (alias.as_str(), field.read(cx).value()));
        signing_key(
            &store,
            selected.as_ref().map(|(alias, pwd)| (*alias, pwd.as_ref())),
        )
    }
}

impl Desktop {
    pub(super) fn lookup_aliases(&mut self, immediate: bool, cx: &mut Context<Self>) {
        // Dropping the GPUI task prevents a stale response from updating a new selection.
        let form = &mut self.signing;
        form.lookup = None;
        form.aliases.clear();
        form.selected = None;
        form.error = None;
        form.loading = false;
        if form.store.read(cx).value().is_empty()
            || self.settings.bundle.keystore.as_os_str().is_empty()
        {
            return;
        }
        let tools = self.settings.bundle.clone();
        form.loading = true;
        form.lookup = Some(cx.spawn(async move |weak, cx| {
            if !immediate {
                cx.background_executor()
                    .timer(Duration::from_millis(750))
                    .await;
            }
            let Ok(password) =
                weak.update(cx, |s, cx| s.signing.store.read(cx).value().to_string())
            else {
                return;
            };
            let result = tokio::spawn(async move { tools.aliases(password).await }).await;
            let _ = weak.update(cx, |s, cx| {
                s.signing.loading = false;
                match result {
                    Ok(Ok(aliases)) => s.signing.aliases = aliases,
                    Ok(Err(e)) => s.signing.error = Some(e.to_string()),
                    Err(_) => s.signing.error = Some("Cannot read keystore".into()),
                }
                cx.notify();
            });
        }));
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Missing {
    Store,
    Alias,
    Key,
}

fn signing_key(
    store: &str,
    selected: Option<(&str, &str)>,
) -> std::result::Result<Arc<SigningKey>, Missing> {
    if store.is_empty() {
        return Err(Missing::Store);
    }
    let (alias, key) = selected
        .filter(|(alias, _)| !alias.is_empty())
        .ok_or(Missing::Alias)?;
    if key.is_empty() {
        return Err(Missing::Key);
    }
    Ok(Arc::new(SigningKey::new(
        alias.to_owned(),
        store.to_owned(),
        key.to_owned(),
    )))
}

#[cfg(test)]
mod tests {
    use super::{Missing, signing_key};

    #[test]
    fn custom_signing_requires_both_passwords_and_an_alias() {
        assert_eq!(signing_key("", None).err(), Some(Missing::Store));
        assert_eq!(signing_key("pwd", None).err(), Some(Missing::Alias));
        assert_eq!(
            signing_key("pwd", Some(("release", ""))).err(),
            Some(Missing::Key)
        );
        assert!(signing_key("pwd", Some(("release", "pwd"))).is_ok());
    }
}
