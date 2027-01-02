use super::DerivedTemplate;
use super::TemplateDesc;
use crate::env::Environment;
use crate::error::Error;
use crate::runtime::TemplateRef;

impl Environment {
    /// Loads the template of a derived struct, cached under the description's key (not a code
    /// hash) so an edited template replaces its entry. Lives in the shared cache under `derive:`.
    pub fn load_derived(&self, desc: &TemplateDesc) -> Result<TemplateRef<'_>, Error> {
        let key = format!("derive:{}", desc.key());
        let fresh = |at| desc.is_fresh(at);
        let check: Option<&dyn Fn(i64) -> bool> = desc.is_reloading().then_some(&fresh);
        let tpl = self.cache.get_or_load(&key, check, || {
            let loaded_at = crate::env::reload::now_secs();
            Ok((self.compile(desc.source())?, loaded_at))
        })?;
        Ok(TemplateRef { env: self, tpl })
    }
}

/// `value.render(env)` for any [`DerivedTemplate`]: loads the template and renders it with
/// the struct as the context.
pub fn render<T: DerivedTemplate + ?Sized>(env: &Environment, value: &T) -> Result<String, Error> {
    env.load_derived(T::template())?.render(value.context())
}

/// Like [`render`], writing to `out` (nothing is written when rendering fails).
pub fn render_to<T: DerivedTemplate + ?Sized, W: std::fmt::Write>(
    env: &Environment,
    value: &T,
    out: &mut W,
) -> Result<(), Error> {
    let html = render(env, value)?;
    out.write_str(&html)
        .map_err(|_| Error::runtime("Cannot write the rendered template to the output."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    #[test]
    fn edits_replace_the_cache_entry_instead_of_adding_one() {
        let dir = std::env::temp_dir().join(format!("twig-derive-reload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("t.twig");
        std::fs::write(&file, "one {{ x }}").unwrap();
        let path = leak(file.display().to_string());
        let desc: &'static TemplateDesc = Box::leak(Box::new(TemplateDesc::reloading(
            "t.twig",
            path,
            "compiled-in {{ x }}",
            path,
        )));
        let env = Environment::new();
        let ctx = crate::context! { "x" => 1 };
        assert_eq!(
            env.load_derived(desc).unwrap().render(&ctx).unwrap(),
            "one 1"
        );
        // the file is "modified in the second it was loaded": always reloaded, never stale
        for i in 0..5 {
            std::fs::write(&file, format!("v{i} {{{{ x }}}}")).unwrap();
            let out = env.load_derived(desc).unwrap().render(&ctx).unwrap();
            assert_eq!(out, format!("v{i} 1"));
        }
        assert_eq!(
            env.cache_stats().entries,
            1,
            "keyed by name, not by code hash"
        );
        // an unreadable file falls back to the compiled-in copy
        std::fs::remove_file(&file).unwrap();
        env.clear_cache();
        let out = env.load_derived(desc).unwrap().render(&ctx).unwrap();
        assert_eq!(out, "compiled-in 1");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn compiled_in_templates_are_never_reloaded() {
        static D: TemplateDesc = TemplateDesc::embedded("e.twig", "test::e", "E{{ x }}");
        assert!(D.is_fresh(0));
        assert!(!D.is_reloading());
        let env = Environment::new();
        let ctx = crate::context! { "x" => 2 };
        let a = env.load_derived(&D).unwrap();
        assert_eq!(a.render(&ctx).unwrap(), "E2");
    }
}
