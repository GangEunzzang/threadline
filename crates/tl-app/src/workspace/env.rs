use crate::{App, AppError, AppResult};
use std::collections::BTreeMap;
use std::path::Path;
use tl_core::ports::Vault;
use tl_core::secrets::{parse_dotenv, valid_name, EnvFileView, EnvNeeds, EnvRow, EnvSettings, EnvSource, EnvVar, ProviderStatus, RunEnvView};
use tl_core::{t, FeatureId};

impl App {
    fn env_settings(&self) -> EnvSettings {
        self.inner.ports.vault.settings(self.repo())
    }

    fn save_env(&self, settings: &EnvSettings) -> AppResult<()> {
        Ok(self.inner.ports.vault.save(self.repo(), settings)?)
    }

    /// Variables and `.env` files for the repository, or for one feature's folder and file choice.
    pub fn env_view(&self, id: Option<&FeatureId>) -> AppResult<RunEnvView> {
        let dir = match id {
            Some(id) => self.feature_dir(id)?,
            None => self.repo().to_path_buf(),
        };
        let vault = &self.inner.ports.vault;
        let s = self.env_settings();
        let feature = id.map(FeatureId::as_str);
        let chosen = s.files_for(feature).to_vec();
        let mut files = Vec::new();
        let mut rows: Vec<EnvRow> = Vec::new();
        for name in vault.env_files(&dir) {
            let vars = vault.read_env_file(&dir, &name).map(|t| parse_dotenv(&t)).unwrap_or_default();
            let on = chosen.contains(&name);
            files.push(EnvFileView { name: name.clone(), vars: vars.len() as u32, on });
            if !on {
                continue;
            }
            for (key, value) in vars {
                let secret = s.file_secret(&key);
                rows.retain(|r| r.name != key);
                let agents = s.to_agents(&key, secret);
                rows.push(EnvRow { shown: (!secret).then_some(value), name: key, source: EnvSource::File, secret, file: Some(name.clone()), replaced: false, missing: false, agents });
            }
        }
        for v in &s.vars {
            for r in rows.iter_mut().filter(|r| r.name == v.name) {
                r.replaced = true;
            }
            let (shown, missing) = match v.source {
                EnvSource::Keychain => (None, vault.secret(self.repo(), &v.name).is_none()),
                _ => (Some(v.value.clone()), false),
            };
            let secret = s.secret(v);
            rows.push(EnvRow { name: v.name.clone(), source: v.source, shown, secret, file: None, replaced: false, missing, agents: s.to_agents(&v.name, secret) });
        }
        let uses = |src: EnvSource| id.is_none() || s.vars.iter().any(|v| v.source == src);
        let one_password = if uses(EnvSource::OnePassword) { vault.one_password() } else { ProviderStatus::Missing };
        let doppler = if uses(EnvSource::Doppler) { vault.doppler() } else { ProviderStatus::Missing };
        Ok(RunEnvView { rows, files, own_files: feature.is_some_and(|f| s.feature_files.contains_key(f)), one_password, doppler })
    }

    /// Adds or replaces a variable. A keychain value goes only to the keychain.
    pub fn env_set(&self, name: &str, source: EnvSource, value: &str) -> AppResult<RunEnvView> {
        let name = name.trim();
        if !valid_name(name) {
            return Err(AppError::Rejected(t!("Use letters, digits and _ for the name, such as STRIPE_SECRET_KEY.", "이름은 영문자, 숫자, _로 써 주세요. 예: STRIPE_SECRET_KEY")));
        }
        let mut s = self.env_settings();
        let keep = s.vars.iter().find(|v| v.name == name).cloned();
        let stored = match source {
            EnvSource::File => return Err(AppError::Rejected(t!("Values from .env files are edited in the file.", ".env 파일의 값은 파일에서 고쳐 주세요."))),
            EnvSource::Keychain => {
                if value.is_empty() {
                    if keep.as_ref().is_none_or(|k| k.source != EnvSource::Keychain) {
                        return Err(AppError::Rejected(t!("Type the secret value.", "비밀 값을 넣어 주세요.")));
                    }
                } else {
                    self.inner.ports.vault.set_secret(self.repo(), name, value)?;
                    self.inner.ports.redactor.add([value.to_string()]);
                }
                String::new()
            }
            EnvSource::OnePassword => {
                let r = value.trim();
                if !r.starts_with("op://") {
                    return Err(AppError::Rejected(t!("Paste a 1Password reference such as op://Dev/Stripe/secret key.", "op://Dev/Stripe/secret key 같은 1Password 참조를 붙여 넣어 주세요.")));
                }
                r.to_string()
            }
            EnvSource::Doppler => {
                let r = value.trim();
                if tl_core::secrets::doppler_ref(r).is_none() {
                    return Err(AppError::Rejected(t!("Write a Doppler reference as doppler://project/config/NAME.", "Doppler 참조는 doppler://project/config/NAME 형식으로 넣어 주세요.")));
                }
                r.to_string()
            }
            EnvSource::Plain => value.to_string(),
        };
        if keep.as_ref().is_some_and(|k| k.source == EnvSource::Keychain) && source != EnvSource::Keychain {
            self.inner.ports.vault.remove_secret(self.repo(), name);
        }
        let var = EnvVar { name: name.into(), source, value: stored };
        match s.vars.iter_mut().find(|v| v.name == name) {
            Some(v) => *v = var,
            None => s.vars.push(var),
        }
        self.save_env(&s)?;
        self.env_view(None)
    }

    pub fn env_remove(&self, name: &str) -> AppResult<RunEnvView> {
        let mut s = self.env_settings();
        if s.vars.iter().any(|v| v.name == name && v.source == EnvSource::Keychain) {
            self.inner.ports.vault.remove_secret(self.repo(), name);
        }
        s.vars.retain(|v| v.name != name);
        self.save_env(&s)?;
        self.env_view(None)
    }

    /// The `.env` files to load: the repository's default, or one feature's own pick (None goes back to the default).
    pub fn env_files(&self, id: Option<&FeatureId>, files: Option<Vec<String>>) -> AppResult<RunEnvView> {
        let mut s = self.env_settings();
        match (id, files) {
            (None, files) => s.files = files.unwrap_or_default(),
            (Some(id), Some(files)) => {
                s.feature_files.insert(id.as_str().to_string(), files);
            }
            (Some(id), None) => {
                s.feature_files.remove(id.as_str());
            }
        }
        self.save_env(&s)?;
        self.env_view(id)
    }

    /// Gives a variable to agent runs or keeps it from them.
    pub fn env_agents(&self, id: Option<&FeatureId>, name: &str, on: bool) -> AppResult<RunEnvView> {
        let mut s = self.env_settings();
        let secret = s.vars.iter().find(|v| v.name == name).map(|v| s.secret(v)).unwrap_or_else(|| s.file_secret(name));
        if on == !secret {
            s.agents.remove(name);
        } else {
            s.agents.insert(name.to_string(), on);
        }
        self.save_env(&s)?;
        self.env_view(id)
    }

    /// Marks a name from a `.env` file as secret or not.
    pub fn env_mark(&self, id: Option<&FeatureId>, name: &str, secret: bool) -> AppResult<RunEnvView> {
        let mut s = self.env_settings();
        if secret == tl_core::secrets::looks_secret(name) {
            s.marked.remove(name);
        } else {
            s.marked.insert(name.to_string(), secret);
        }
        self.save_env(&s)?;
        self.learn_secrets(&match id {
            Some(id) => self.feature_dir(id)?,
            None => self.repo().to_path_buf(),
        });
        self.env_view(id)
    }

    /// Remembers this repository's secret values so they are masked wherever they would show.
    pub fn learn_secrets(&self, dir: &Path) {
        let vault = &self.inner.ports.vault;
        let s = self.env_settings();
        let mut found: Vec<String> = s.vars.iter().filter(|v| v.source == EnvSource::Keychain).filter_map(|v| vault.secret(self.repo(), &v.name)).collect();
        for d in [self.repo(), dir] {
            for f in vault.env_files(d) {
                let vars = vault.read_env_file(d, &f).map(|t| parse_dotenv(&t)).unwrap_or_default();
                found.extend(vars.into_iter().filter(|(k, _)| s.file_secret(k)).map(|(_, v)| v));
            }
        }
        self.inner.ports.redactor.add(found);
    }

    /// The variables a command Threadline starts in `dir` gets: chosen `.env` files, then the ones set here.
    pub(crate) fn run_env(&self, id: Option<&FeatureId>, dir: &Path) -> AppResult<Vec<(String, String)>> {
        self.resolve_env(id, dir, false)
    }

    /// The variables marked for agents. One that can't be read right now is left out rather than stopping the run.
    pub(crate) fn repo_agent_env(&self, dir: &Path) -> AppResult<Vec<(String, String)>> {
        self.resolve_env(None, dir, true)
    }

    fn resolve_env(&self, id: Option<&FeatureId>, dir: &Path, agents: bool) -> AppResult<Vec<(String, String)>> {
        let vault = &self.inner.ports.vault;
        let s = self.env_settings();
        let mut env: Vec<(String, String)> = Vec::new();
        let mut put = |k: String, v: String| {
            env.retain(|(n, _)| *n != k);
            env.push((k, v));
        };
        for f in s.files_for(id.map(FeatureId::as_str)) {
            for (k, v) in vault.read_env_file(dir, f).map(|t| parse_dotenv(&t)).unwrap_or_default() {
                if !agents || s.to_agents(&k, s.file_secret(&k)) {
                    put(k, v);
                }
            }
        }
        let mut secrets = Vec::new();
        for v in &s.vars {
            if agents && !s.to_agents(&v.name, s.secret(v)) {
                continue;
            }
            let read = || -> AppResult<String> {
                Ok(match v.source {
                EnvSource::Plain | EnvSource::File => v.value.clone(),
                EnvSource::Keychain => vault
                    .secret(self.repo(), &v.name)
                    .ok_or_else(|| AppError::Rejected(t!("{} has no value in the keychain. Set it again in Repository setup.", "{}의 값이 키체인에 없어요. 저장소 설정에서 다시 넣어 주세요.", v.name)))?,
                EnvSource::OnePassword => vault
                    .op_read(&v.value)
                    .map_err(|e| AppError::Rejected(t!("Couldn't read {} from 1Password: {e}", "1Password에서 {}을(를) 읽지 못했어요: {e}", v.name)))?,
                EnvSource::Doppler => vault
                    .doppler_read(&v.value)
                    .map_err(|e| AppError::Rejected(t!("Couldn't read {} from Doppler: {e}", "Doppler에서 {}을(를) 읽지 못했어요: {e}", v.name)))?,
                })
            };
            let value = match read() {
                Ok(value) => value,
                Err(_) if agents => continue,
                Err(e) => return Err(e),
            };
            if s.secret(v) {
                secrets.push(value.clone());
            }
            put(v.name.clone(), value);
        }
        self.inner.ports.redactor.add(secrets);
        self.learn_secrets(dir);
        Ok(env)
    }

    /// What this repository's commands need from the Mac when it lives on an SSH host.
    pub fn env_needs(&self) -> EnvNeeds {
        self.env_settings().needs()
    }

    /// Takes the secret values the Mac read for this repository; they stay in memory and are masked like any other.
    pub fn env_lend(&self, keychain: &BTreeMap<String, String>, refs: &BTreeMap<String, String>) -> AppResult<()> {
        self.inner.ports.vault.lend(self.repo(), keychain, refs)?;
        self.inner.ports.redactor.add(keychain.values().chain(refs.values()).cloned());
        Ok(())
    }
}

/// Reads on this Mac what a repository on an SSH host needs, under `key` (its `ssh://` name).
/// A value that can't be read is left out; the host then reads it itself if it can.
pub fn secrets_to_lend(vault: &dyn Vault, key: &Path, needs: &EnvNeeds) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let keychain = needs.keychain.iter().filter_map(|name| vault.secret(key, name).map(|v| (name.clone(), v))).collect();
    let refs = needs
        .refs
        .iter()
        .filter_map(|r| if r.starts_with("op://") { vault.op_read(r) } else { vault.doppler_read(r) }.ok().map(|v| (r.clone(), v)))
        .collect();
    (keychain, refs)
}
