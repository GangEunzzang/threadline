use tl_core::t;
use crate::repos::Repos;
use serde::Serialize;
use serde_json::Value;
use tl_api::Request;
use tl_app::session::SendOptions;
use tl_core::ports::Terminals;

fn json<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

pub fn handle(repos: &Repos, req: Request) -> Result<Value, String> {
    let e = |err: tl_app::AppError| err.to_string();
    match req {
        Request::DaemonInfo => json(tl_api::DaemonInfo {
            version: env!("CARGO_PKG_VERSION").into(),
            exe: std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            started_ms: repos.started_ms,
            running: repos.running(),
        }),
        Request::DaemonShutdown => {
            if repos.running() > 0 {
                return Err(t!("Agents are still working.", "에이전트가 아직 작업 중이에요."));
            }
            repos.save_terminals();
            repos.remotes.shutdown();
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(150));
                std::process::exit(0);
            });
            json(())
        }
        Request::RepoOpen { path } => json(repos.open(&path)?.1),
        Request::RepoRecent => json(repos.recent()),
        Request::RepoSetup { repo } => json(repos.get(&repo)?.setup_report().map_err(e)?),
        Request::ConfigSave { repo, config } => json(repos.get(&repo)?.save_config(&config).map_err(e)?),
        Request::SampleCreate => {
            let dir = crate::sample::create(&repos.data_dir)?;
            let (app, info) = repos.open(&dir.to_string_lossy())?;
            let feature = app.create_feature(crate::sample::FEATURE).map_err(e)?;
            json(tl_api::SampleCreated { repo: info, feature: feature.id })
        }
        Request::AgentsDetect => json(tl_agents::builtin(repos.claude.clone()).iter().map(|a| a.detect()).collect::<Vec<_>>()),
        Request::AgentsUsage { refresh } => json(repos.usage.reports(refresh.unwrap_or(false))),
        Request::FeaturesList { repo } => json(repos.get(&repo)?.list_features().map_err(e)?),
        Request::FeatureGet { repo, id } => json(repos.get(&repo)?.feature(&id).map_err(e)?),
        Request::FeatureThread { repo, id } => json(repos.get(&repo)?.thread(&id).map_err(e)?),
        Request::FeatureCreate { repo, description, from } => {
            let app = repos.get(&repo)?;
            let from = app.branch_from(from.as_deref()).map_err(e)?;
            let feature = app.create_feature(&description).map_err(e)?;
            json(app.start_from(&feature.id, from).map_err(e)?)
        }
        Request::SpecEdit { repo, id, body } => json(repos.get(&repo)?.edit_spec(&id, &body).map_err(e)?),
        Request::SpecReview { repo, id } => json(repos.get(&repo)?.review_spec(&id).map_err(e)?),
        Request::SpecAnswer { repo, id, question, answer } => json(repos.get(&repo)?.answer_question(&id, &question, &answer).map_err(e)?),
        Request::SpecAsk { repo, id, question } => json(repos.get(&repo)?.ask_spec(&id, &question).map_err(e)?),
        Request::SpecAdd { repo, id, suggestion } => json(repos.get(&repo)?.add_to_spec(&id, &suggestion).map_err(e)?),
        Request::MessageSendQueued { repo, id } => json(repos.get(&repo)?.send_queued(&id).map_err(e)?),
        Request::MessageCancel { repo, id, seq } => json(repos.get(&repo)?.cancel_queued(&id, seq).map_err(e)?),
        Request::SpecVerify { repo, id } => json(repos.get(&repo)?.verify_spec(&id).map_err(e)?),
        Request::SpecApprove { repo, id } => json(repos.get(&repo)?.approve_spec(&id).map_err(e)?),
        Request::TermRun { repo, id, command } => json(repos.get(&repo)?.run_command(&id, &command).map_err(e)?),
        Request::ProcessGet { repo, id, kind } => json(repos.get(&repo)?.process(&id, kind)),
        Request::ProcessStop { repo, id, kind } => {
            repos.get(&repo)?.stop_process(&id, kind);
            json(())
        }
        Request::PreviewGet { repo, id } => json(repos.get(&repo)?.preview(&id).map_err(e)?),
        Request::PreviewStart { repo, id } => json(repos.get(&repo)?.start_preview(&id).map_err(e)?),
        Request::TermOpen { repo, id, resume } => json(repos.get(&repo)?.open_terminal(&id, resume).map_err(e)?),
        Request::TermLayout { repo, id } => json(repos.get(&repo)?.term_layout(&id).map_err(e)?),
        Request::TermSave { repo, id, layout } => json(repos.get(&repo)?.save_term_layout(&id, layout).map_err(e)?),
        Request::TermAttach { repo, id, pane, cols, rows, restart } => json(repos.get(&repo)?.attach_pane(&id, &pane, cols, rows, restart).map_err(e)?),
        Request::TermWrite { repo, pane, data } => json(repos.get(&repo)?.write_pane(&pane, &data).map_err(e)?),
        Request::TermResize { repo, pane, cols, rows } => json(repos.get(&repo)?.resize_pane(&pane, cols, rows).map_err(e)?),
        Request::MessageSend { repo, id, text, agent, allow_commands, attachments, target, model } => {
            let options = SendOptions { agent, allow_commands: allow_commands.unwrap_or(true), attachments, target, model, account: None, fresh: false };
            json(repos.get(&repo)?.send_message(&id, &text, options).map_err(e)?)
        }
        Request::MessageEditQueued { repo, id, seq, text } => json(repos.get(&repo)?.edit_queued(&id, seq, &text).map_err(e)?),
        Request::MessageReorderQueued { repo, id, seqs } => json(repos.get(&repo)?.reorder_queued(&id, &seqs).map_err(e)?),
        Request::ModelsList { repo } => json(repos.get(&repo)?.models().map_err(e)?),
        Request::ModelsSetDefault { repo, agent, choice } => json(repos.get(&repo)?.set_default_model(&agent, &choice).map_err(e)?),
        Request::AttachPaste { repo, id, png_base64 } => json(repos.get(&repo)?.save_paste(&id, &png_base64).map_err(e)?),
        Request::FeatureDiff { repo, id, path } => json(repos.get(&repo)?.file_diff(&id, &path).map_err(e)?),
        Request::ChecksSuggest { repo, id } => json(repos.get(&repo)?.suggest_checks(&id).map_err(e)?),
        Request::ChecksRun { repo, id, command } => json(repos.get(&repo)?.run_checks(&id, &command).map_err(e)?),
        Request::QaVerify { repo, id } => json(repos.get(&repo)?.verify_qa(&id).map_err(e)?),
        Request::ShipOptions { repo, id } => json(repos.get(&repo)?.ship_options(&id).map_err(e)?),
        Request::ShipRun { repo, id, method, text, draft } => json(repos.get(&repo)?.ship_as(&id, method, text, draft.unwrap_or(false)).map_err(e)?),
        Request::WorktreesList { repo } => json(repos.get(&repo)?.worktrees().map_err(e)?),
        Request::WorktreesKeep { repo, id, keep } => json(repos.get(&repo)?.keep_worktree(&id, keep).map_err(e)?),
        Request::WorktreesRemove { repo, id } => json(repos.get(&repo)?.remove_worktree(&id).map_err(e)?),
        Request::RunsList { repo } => json(repos.get(&repo)?.runs().map_err(e)?),
        Request::RepoClone { url, parent } => {
            let path = tl_git::clone_repo(&url, std::path::Path::new(&parent)).map_err(|err| err.to_string())?;
            json(repos.open(&path.to_string_lossy())?.1)
        }
        Request::IssuesTrackers { repo } => json(repos.get(&repo)?.trackers()),
        Request::IssuesList { repo, source, query } => json(repos.get(&repo)?.issues(source, &query).map_err(e)?),
        Request::IssuesConnect { repo, source, fields } => json(repos.get(&repo)?.connect_tracker(source, &fields).map_err(e)?),
        Request::FeatureFromIssue { repo, issue, from } => {
            let app = repos.get(&repo)?;
            let from = app.branch_from(from.as_deref()).map_err(e)?;
            let feature = app.feature_from_issue(issue).map_err(e)?;
            json(app.start_from(&feature.id, from).map_err(e)?)
        }
        Request::DesignReopen { repo, id } => json(repos.get(&repo)?.reopen_design(&id).map_err(e)?),
        Request::DesignImport { repo, id, image } => json(repos.get(&repo)?.import_design(&id, &image).map_err(e)?),
        Request::AccountsList { refresh } => json(repos.usage.accounts(refresh.unwrap_or(false))),
        Request::AccountsAdd { agent } => {
            let account = repos.usage.add_account(&agent).map_err(e)?;
            let cmd = repos.usage.sign_in_command(&agent, &account).map_err(e)?;
            json(tl_api::AccountSignIn { agent, account, command: cmd.command, opened: false, error: None })
        }
        Request::AccountsPane { agent, id, cols, rows, restart } => json(repos.sign_in_pane(&agent, &id, cols, rows, restart)?),
        Request::AccountsPaneWrite { pane, data } => json(repos.account_pane(&pane)?.write(&pane, data.as_bytes()).map_err(|err| err.to_string())?),
        Request::AccountsPaneResize { pane, cols, rows } => json(repos.account_pane(&pane)?.resize(&pane, cols, rows).map_err(|err| err.to_string())?),
        Request::AccountsPaneClose { pane } => {
            repos.account_pane(&pane)?.close(&pane);
            json(())
        }
        Request::AccountsSignIn { agent, id } => json(sign_in(repos, &agent, &id)?),
        Request::AccountsRemove { agent, id } => {
            repos.close_sign_in(&agent, &id);
            repos.usage.remove_account(&agent, &id).map_err(e)?;
            json(repos.usage.accounts(false))
        }
        Request::AccountsOrder { agent, ids } => {
            repos.usage.reorder_accounts(&agent, &ids).map_err(e)?;
            json(repos.usage.accounts(false))
        }
        Request::AccountsDefault { agent, id } => {
            repos.usage.set_default_account(&agent, &id).map_err(e)?;
            json(repos.usage.accounts(false))
        }
        Request::AccountsPrefs { prefs } => {
            repos.usage.set_prefs(prefs).map_err(e)?;
            json(repos.usage.accounts(false))
        }
        Request::FeatureAccount { repo, id, agent, account } => json(repos.get(&repo)?.pick_account(&id, &agent, &account).map_err(e)?),
        Request::MachineGet => json(repos.machine.view()),
        Request::MachineSet { prefs } => {
            repos.machine.save(prefs)?;
            repos.claude.set(prefs.user_tools);
            repos.claude.set_allow_user_mcp(prefs.allow_user_mcp);
            repos.machine.keep_awake(repos.running());
            json(repos.machine.view())
        }
        Request::OpenApps => json(tl_core::ports::Processes::installed_apps(repos.processes())),
        Request::OpenIn { repo, id, app } => json(repos.get(&repo)?.open_in(&id, app).map_err(e)?),
        Request::AgentsTools { repo } => {
            let app = repo.as_deref().map(|r| repos.get(r)).transpose()?;
            let allowed = app.as_ref().map(|a| a.always_allowed()).unwrap_or_default();
            json(repos.claude.view(app.as_ref().map(|a| a.repo()), allowed))
        }
        Request::ToolsAllow { repo, id, rule, always, allow_commands } => {
            json(repos.get(&repo)?.allow_tool(&id, &rule, always, allow_commands.unwrap_or(true)).map_err(e)?)
        }
        Request::ToolsRemember { repo, rule } => json(repos.get(&repo)?.remember_tool(&rule).map_err(e)?),
        Request::ToolsForget { repo, rule } => json(repos.get(&repo)?.forget_tool(&rule).map_err(e)?),
        Request::SettingsLocale { lang } => {
            tl_core::i18n::set_korean(lang == "ko");
            json(())
        }
        Request::MapGet { repo } => json(repos.get(&repo)?.feature_map().map_err(e)?),
        Request::MapDraft { repo } => json(repos.get(&repo)?.draft_map().map_err(e)?),
        Request::MapSave { repo, map } => json(repos.get(&repo)?.save_map(&map).map_err(e)?),
        Request::MapRun { repo, screen } => json(repos.get(&repo)?.run_screen(&screen).map_err(e)?),
        Request::MapRuns { repo, screen, feature } => json(repos.get(&repo)?.screen_runs(&screen, feature.as_ref()).map_err(e)?),
        Request::MapCancel { repo, feature, screen } => json(repos.get(&repo)?.cancel_screen_run(feature.as_ref(), &screen)),
        Request::MapCompare { repo, screen, run } => json(repos.get(&repo)?.compare_run(&screen, &run).map_err(e)?),
        Request::QaScreens { repo, id } => json(repos.get(&repo)?.feature_screens(&id).map_err(e)?),
        Request::QaRunScreens { repo, id } => json(repos.get(&repo)?.run_feature_screens(&id).map_err(e)?),
        Request::MapRunFile { repo, run, name } => json(repos.get(&repo)?.run_file(&run, &name).map_err(e)?),
        Request::MapSendBack { repo, screen, run, step } => json(repos.get(&repo)?.send_back_step(&screen, &run, step as usize).map_err(e)?),
        Request::MapPrototype { repo } => json(repos.get(&repo)?.prototype().map_err(e)?),
        Request::MapPrototypeExport { repo, path } => json(repos.get(&repo)?.export_prototype(&path).map_err(e)?),
        Request::SetupStarters { repo } => json(repos.get(&repo)?.starters().map_err(e)?),
        Request::SetupWriteStarter { repo, kind, use_on_map } => json(repos.get(&repo)?.write_starter(kind, use_on_map).map_err(e)?),
        Request::ShipDraft { repo, id } => json(repos.get(&repo)?.pr_draft(&id).map_err(e)?),
        Request::PrStatus { repo, id } => json(repos.get(&repo)?.pr_status(&id).map_err(e)?),
        Request::PrFeedback { repo, id } => json(repos.get(&repo)?.pr_feedback(&id).map_err(e)?),
        Request::PrMerge { repo, id, method, auto } => json(repos.get(&repo)?.merge_pr(&id, method, auto).map_err(e)?),
        Request::PrAutoOff { repo, id } => json(repos.get(&repo)?.cancel_auto_merge(&id).map_err(e)?),
        Request::PrReady { repo, id } => json(repos.get(&repo)?.mark_pr_ready(&id).map_err(e)?),
        Request::BranchesList { repo } => json(repos.get(&repo)?.branches().map_err(e)?),
        Request::BranchStatus { repo, id } => json(repos.get(&repo)?.branch_status(&id).map_err(e)?),
        Request::BranchUpdate { repo, id } => json(repos.get(&repo)?.update_branch(&id).map_err(e)?),
        Request::BranchSendConflicts { repo, id, files } => json(repos.get(&repo)?.send_conflicts(&id, &files).map_err(e)?),
        Request::DesignPinAdd { repo, id, round, key, x, y, text } => json(repos.get(&repo)?.add_pin(&id, &tl_core::VariantTarget { round, key }, x, y, &text).map_err(e)?),
        Request::DesignPinResolve { repo, id, pin } => json(repos.get(&repo)?.resolve_pin(&id, &pin).map_err(e)?),
        Request::DesignPinsSend { repo, id, allow_commands } => {
            let options = SendOptions { allow_commands: allow_commands.unwrap_or(true), ..SendOptions::default() };
            json(repos.get(&repo)?.send_pins(&id, options).map_err(e)?)
        }
        Request::PreviewPickShot { repo, id, url, width, height } => json(repos.get(&repo)?.pick_shot(&id, &url, width, height).map_err(e)?),
        Request::PreviewSavePick { repo, id, png_base64 } => json(repos.get(&repo)?.save_pick(&id, &png_base64).map_err(e)?),
        Request::DesignStart { repo, id, brief, allow_commands, references } => {
            let options = SendOptions { allow_commands: allow_commands.unwrap_or(true), attachments: references.unwrap_or_default(), ..SendOptions::default() };
            json(repos.get(&repo)?.request_design(&id, &brief, options).map_err(e)?)
        }
        Request::DesignVariants { repo, id, round } => json(repos.get(&repo)?.design_variants(&id, round).map_err(e)?),
        Request::DesignFile { repo, id, path } => json(repos.get(&repo)?.design_file(&id, &path).map_err(e)?),
        Request::DesignApprove { repo, id, round, key } => json(repos.get(&repo)?.approve_design(&id, round, &key).map_err(e)?),
        Request::DesignSkip { repo, id } => json(repos.get(&repo)?.skip_design(&id).map_err(e)?),
        Request::DesignsLibrary { repo } => json(repos.get(&repo)?.design_library().map_err(e)?),
        Request::DesignsCapture { repo, screen, url } => json(repos.get(&repo)?.capture_screen(&screen, &url).map_err(e)?),
        Request::DesignCapture { repo, id, url, reference } => json(repos.get(&repo)?.capture_feature(&id, &url, reference.unwrap_or(false)).map_err(e)?),
        Request::DesignsSignIn { repo, url } => json(repos.get(&repo)?.sign_in_for_captures(&url).map_err(e)?),
        Request::DesignsLastCapture { repo, screen } => json(repos.get(&repo)?.last_capture(&screen)),
        Request::DsGet { repo } => json(repos.get(&repo)?.design_system()),
        Request::DsPresets => json(tl_project::design_presets()),
        Request::DsFork { repo, preset, name } => json(repos.get(&repo)?.fork_design_system(&preset, &name).map_err(e)?),
        Request::DsSave { repo, tokens } => json(repos.get(&repo)?.save_design_tokens(&tokens).map_err(e)?),
        Request::DsImport { repo, file } => json(repos.get(&repo)?.import_design_tokens(&file).map_err(e)?),
        Request::DsFix { repo } => json(repos.get(&repo)?.fix_off_system().map_err(e)?),
        Request::RunStop { repo, id } => json(repos.get(&repo)?.stop_run(&id).map_err(e)?),
        Request::RunCancelResume { repo, id } => json(repos.get(&repo)?.cancel_resume(&id).map_err(e)?),
        Request::DocsGet { repo } => json(repos.get(&repo)?.docs_view().map_err(e)?),
        Request::DocsRead { repo, path } => json(repos.get(&repo)?.read_doc(&path).map_err(e)?),
        Request::DocsImage { repo, path } => json(repos.get(&repo)?.doc_image(&path).map_err(e)?),
        Request::DocsSearch { repo, query } => json(repos.get(&repo)?.search_docs(&query).map_err(e)?),
        Request::DocsDraft { repo, id } => json(repos.get(&repo)?.draft_docs(&id).map_err(e)?),
        Request::DocsStop { repo, id } => json(repos.get(&repo)?.stop_doc_draft(&id).map_err(e)?),
        Request::DocsAccept { repo, id, path, text } => json(repos.get(&repo)?.accept_doc_change(&id, &path, text).map_err(e)?),
        Request::DocsDismiss { repo, id, path } => json(repos.get(&repo)?.dismiss_doc_change(&id, &path).map_err(e)?),
        Request::DocsRestore { repo, id, path } => json(repos.get(&repo)?.restore_doc_change(&id, &path).map_err(e)?),
        Request::ReleasesGet { repo } => json(repos.get(&repo)?.releases().map_err(e)?),
        Request::ReleaseDraft { repo } => json(repos.get(&repo)?.release_draft().map_err(e)?),
        Request::ReleaseStart { repo, note } => json(repos.get(&repo)?.start_release(&note).map_err(e)?),
        Request::ReleasePreview { repo, branch } => json(repos.get(&repo)?.preview_branch(&branch).map_err(e)?),
        Request::ReleasePromote { repo, id } => json(repos.get(&repo)?.promote_release(id).map_err(e)?),
        Request::ReleaseCancel { repo, id } => json(repos.get(&repo)?.cancel_release(id).map_err(e)?),
        Request::ReleaseRollback { repo, to } => json(repos.get(&repo)?.roll_back(to).map_err(e)?),
        Request::ReleaseNote { repo, id, note } => json(repos.get(&repo)?.edit_release_note(id, &note).map_err(e)?),
        Request::PinsList { repo } => json(repos.get(&repo)?.pins().map_err(e)?),
        Request::PromptsList { repo } => json(repos.get(&repo)?.prompts().map_err(e)?),
        Request::PromptsSave { repo, text, name } => json(repos.get(&repo)?.save_prompt(&text, name.as_deref()).map_err(e)?),
        Request::PromptsRemove { repo, id } => json(repos.get(&repo)?.remove_prompt(&id).map_err(e)?),
        Request::PinsSet { repo, ids } => json(repos.get(&repo)?.set_pins(&ids).map_err(e)?),
        Request::SessionRewindPreview { repo, id, seq } => json(repos.get(&repo)?.rewind_preview(&id, seq).map_err(e)?),
        Request::SessionRewind { repo, id, seq, chat, files } => json(repos.get(&repo)?.rewind(&id, seq, chat, files).map_err(e)?),
        Request::SessionUndoRewind { repo, id } => json(repos.get(&repo)?.undo_rewind(&id).map_err(e)?),
        Request::SessionFork { repo, id, seq } => json(repos.get(&repo)?.fork(&id, seq).map_err(e)?),
        Request::TaskStop { repo, id, task } => json(repos.get(&repo)?.stop_task(&id, &task).map_err(e)?),
        Request::SessionsList { repo, query } => json(repos.get(&repo)?.agent_sessions(&query).map_err(e)?),
        Request::SessionsGet { repo, agent, id } => json(repos.get(&repo)?.agent_session(&agent, &id).map_err(e)?),
        Request::SessionsAdopt { repo, agent, id, into } => json(repos.get(&repo)?.adopt_session(&agent, &id, into.as_ref()).map_err(e)?),
        Request::FilesList { repo, id, dir } => json(repos.get(&repo)?.list_files(&id, &dir).map_err(e)?),
        Request::FilesRead { repo, id, path } => json(repos.get(&repo)?.read_file(&id, &path).map_err(e)?),
        Request::FilesWrite { repo, id, path, text, version } => json(repos.get(&repo)?.write_file(&id, &path, &text, &version).map_err(e)?),
        Request::FilesCreate { repo, id, path, dir } => json(repos.get(&repo)?.create_file(&id, &path, dir).map_err(e)?),
        Request::FilesRename { repo, id, from, to } => json(repos.get(&repo)?.rename_file(&id, &from, &to).map_err(e)?),
        Request::FilesDelete { repo, id, path } => json(repos.get(&repo)?.delete_file(&id, &path).map_err(e)?),
        Request::FilesRestore { repo, id, token } => json(repos.get(&repo)?.restore_file(&id, &token).map_err(e)?),
        Request::FilesTrashed { repo, id } => json(repos.get(&repo)?.trashed_files(&id).map_err(e)?),
        Request::FilesImport { repo, id, paths, dir } => json(repos.get(&repo)?.import_files(&id, &paths, &dir).map_err(e)?),
        Request::FilesBase { repo, id, path } => json(repos.get(&repo)?.base_file(&id, &path).map_err(e)?),
        Request::FilesSearch { repo, id, query, limit } => json(repos.get(&repo)?.search_files(id.as_ref(), &query, limit).map_err(e)?),
        Request::ProjectsList => json(repos.projects.list()),
        Request::ProjectsCreate { name, repos: members } => json(repos.projects.create(&name, &members)?),
        Request::ProjectsRename { project, name } => json(repos.projects.rename(&project, &name)?),
        Request::ProjectsAddRepo { project, other } => json(repos.projects.add_repo(&project, &other)?),
        Request::ProjectsRemoveRepo { project, other } => json(repos.projects.remove_repo(&project, &other)?),
        Request::ProjectsDelete { project } => json(repos.projects.delete(&project)?),
        Request::LinkedAdd { repo, id, other } => json(repos.get(&repo)?.link_repo(&id, &other).map_err(e)?),
        Request::LinkedRemove { repo, id, other } => json(repos.get(&repo)?.unlink_repo(&id, &other).map_err(e)?),
        Request::LinkedStatus { repo, id } => json(repos.get(&repo)?.linked_status(&id).map_err(e)?),
        Request::LinkedDiff { repo, id, other, path } => json(repos.get(&repo)?.linked_diff(&id, &other, &path).map_err(e)?),
        Request::LinkedChecks { repo, id, other, command } => json(repos.get(&repo)?.run_linked_checks(&id, &other, command.as_deref()).map_err(e)?),
        Request::FeatureFolder { repo, id } => json(repos.get(&repo)?.feature_folder(&id).map_err(e)?),
        Request::HostsApps => {
            let installed = tl_core::ports::Processes::installed_apps(repos.processes());
            json(tl_checks::REMOTE_APPS.iter().copied().filter(|a| installed.contains(a)).collect::<Vec<_>>())
        }
        Request::HostsList => json(repos.remotes.list()),
        Request::HostsTest { alias } => json(repos.remotes.test(&alias)?),
        Request::HostsAdd { alias } => json(repos.remotes.add(&alias)?),
        Request::HostsRemove { alias } => json(repos.remotes.remove(&alias)?),
        Request::HostsConnect { alias } => json(repos.remotes.connect(&alias)?),
        Request::HostsDisconnect { alias } => json(repos.remotes.disconnect(&alias)?),
        Request::HostsRecent { alias } => json(repos.remotes.recent(&alias)?),
        Request::CrashList => json(crate::crashes::list(&repos.data_dir, &repos.repo_names())),
        Request::CrashDelete { id } => json(crate::crashes::delete(&repos.data_dir, &id)?),
    }
}

/// Opens Terminal on the agent's sign-in for one account. The command names a folder, never a secret.
fn sign_in(repos: &Repos, agent: &str, account: &str) -> Result<tl_api::AccountSignIn, String> {
    let cmd = repos.usage.sign_in_command(agent, account).map_err(|err| err.to_string())?;
    let opened = tl_core::ports::Processes::open_terminal(repos.processes(), &cmd.dir, Some(&cmd.command));
    Ok(tl_api::AccountSignIn { agent: agent.into(), account: account.into(), command: cmd.command, opened: opened.is_ok(), error: opened.err().map(|err| err.to_string()) })
}
