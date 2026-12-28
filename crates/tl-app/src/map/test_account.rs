use crate::{App, AppError, AppResult};
use tl_core::secrets::parse_dotenv;
use tl_core::t;
use tl_core::test_account::{find, may_hold, FileAccount, FoundAccount, KeptAccount, TestAccount, TestAccountPick, TestAccountView, SECRET_NAME};

impl App {
    fn file_values(&self, file: &str) -> Vec<(String, String)> {
        self.inner.ports.vault.read_env_file(self.repo(), file).map(|t| parse_dotenv(&t)).unwrap_or_default()
    }

    fn found_account(&self) -> Option<(FileAccount, String)> {
        self.inner.ports.vault.env_files(self.repo()).into_iter().filter(|f| may_hold(f)).find_map(|file| {
            let vars = self.file_values(&file);
            let (id_name, password_name) = find(&vars)?;
            let id = vars.into_iter().find(|(n, _)| *n == id_name)?.1;
            Some((FileAccount { file, id_name, password_name }, id))
        })
    }

    fn kept_account(&self) -> Option<KeptAccount> {
        KeptAccount::from_text(&self.inner.ports.vault.secret(self.repo(), SECRET_NAME)?)
    }

    pub fn test_account_view(&self) -> TestAccountView {
        let (id, file) = match self.kept_account() {
            Some(KeptAccount::Typed { id, .. }) => (Some(id), None),
            Some(KeptAccount::File(f)) => (Some(self.file_values(&f.file).into_iter().find(|(n, _)| *n == f.id_name).map_or(f.id_name, |v| v.1)), Some(f.file)),
            None => (None, None),
        };
        TestAccountView { id, file, found: self.found_account().map(|(f, id)| FoundAccount { file: f.file, id }) }
    }

    /// Keeps the account in the keychain, or forgets it.
    pub fn set_test_account(&self, pick: Option<TestAccountPick>) -> AppResult<TestAccountView> {
        let vault = &self.inner.ports.vault;
        let keep = match pick {
            None => {
                vault.remove_secret(self.repo(), SECRET_NAME);
                return Ok(self.test_account_view());
            }
            Some(TestAccountPick::Found) => KeptAccount::File(self.found_account().ok_or_else(|| AppError::Rejected(t!("There is no test account in the .env files any more.", ".env 파일에 테스트 계정이 더 이상 없어요.")))?.0),
            Some(TestAccountPick::Typed { id, password }) => {
                if id.trim().is_empty() || password.is_empty() {
                    return Err(AppError::Rejected(t!("Fill in both the ID and the password.", "아이디와 비밀번호를 모두 넣어 주세요.")));
                }
                self.inner.ports.redactor.add([password.clone()]);
                KeptAccount::Typed { id: id.trim().to_string(), password }
            }
        };
        vault.set_secret(self.repo(), SECRET_NAME, &keep.to_text())?;
        Ok(self.test_account_view())
    }

    /// The account to sign in with, when one is set.
    pub(super) fn test_account(&self) -> Result<Option<TestAccount>, String> {
        let vault = &self.inner.ports.vault;
        let account = match self.kept_account() {
            None => return Ok(None),
            Some(KeptAccount::Typed { id, password }) => TestAccount { id, password },
            Some(KeptAccount::File(f)) => {
                let vars = self.file_values(&f.file);
                let read = |name: &str| -> Result<String, String> {
                    let value = vars.iter().find(|(n, v)| n == name && !v.is_empty()).map(|(_, v)| v.clone()).ok_or_else(|| t!("{name} is no longer in {}.", "{}에 {name} 값이 더 이상 없어요.", f.file))?;
                    if value.starts_with("op://") { vault.op_read(&value).map_err(|e| e.to_string()) } else { Ok(value) }
                };
                TestAccount { id: read(&f.id_name)?, password: read(&f.password_name)? }
            }
        };
        self.inner.ports.redactor.add([account.password.clone()]);
        Ok(Some(account))
    }
}
