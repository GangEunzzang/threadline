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

/// An enforcement view, saying whether the git hooks have a command-line tool to call.
fn enforce(v: tl_app::AppResult<tl_core::rule_checks::EnforceView>) -> Result<Value, String> {
    let mut v = v.map_err(|e| e.to_string())?;
    v.ready = crate::cli::bundled().is_some();
    json(v)
}

pub fn handle(repos: &Repos, req: Request) -> Result<Value, String> {
    let e = |err: tl_app::AppError| err.to_string();
    match req {
        Request::DaemonInfo => json(tl_api::DaemonInfo {
            version: tl_core::VERSION.into(),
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
            repos.plugins.stop_all();
            repos.browsers.close_all();
            repos.stop_processes();
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(150));
                std::process::exit(0);
            });
            json(())
        }
        Request::RepoOpen { path } => json(repos.open(&path)?.1),
        Request::RepoRecent => json(repos.recent()),
        Request::RepoNearby { path } => json(crate::repos::nearby(&path)),
        Request::RepoCheck { path } => json(crate::repos::Repos::check(&path)),
        Request::RepoRelocate { from, to } => json(repos.relocate(&from, &to)?),
        Request::RepoSetup { repo } => json(repos.get(&repo)?.setup_report().map_err(e)?),
        Request::ConfigSave { repo, config } => json(repos.get(&repo)?.save_config(&config).map_err(e)?),
        Request::RecordGet { repo } => json(repos.get(&repo)?.record_view()),
        Request::RecordSet { repo, mode, committed } => json(repos.get(&repo)?.set_record_mode(mode, committed).map_err(e)?),
        Request::SampleCreate => {
            let dir = crate::sample::create(&repos.data_dir)?;
            let (app, info) = repos.open(&dir.to_string_lossy())?;
            let feature = app.create_feature(crate::sample::FEATURE).map_err(e)?;
            json(tl_api::SampleCreated { repo: info, feature: feature.id })
        }
        Request::AgentsDetect => json(repos.agents.all().iter().map(|a| a.detect()).collect::<Vec<_>>()),
        Request::AgentsUsage { refresh } => json(repos.usage.reports(refresh.unwrap_or(false))),
        Request::FeaturesList { repo } => json(repos.get(&repo)?.list_features().map_err(e)?),
        Request::FeatureGet { repo, id } => json(repos.get(&repo)?.feature(&id).map_err(e)?),
        Request::FeatureThread { repo, id } => json(repos.get(&repo)?.thread(&id).map_err(e)?),
        Request::FeatureCreate { repo, description, from, on, only, repos: picks } => {
            let app = repos.get(&repo)?;
            let view = start(&app, from, on, picks, || app.create_feature(&description)).map_err(e)?;
            match only.filter(|o| !o.is_empty()) {
                Some(folders) => json(app.set_partial_checkout(&view.id, &folders).map_err(e)?),
                None => json(view),
            }
        }
        Request::RepoLayout { repo } => json(repos.get(&repo)?.layout().map_err(e)?),
        Request::FeaturePartialCheckout { repo, id, folders } => json(repos.get(&repo)?.set_partial_checkout(&id, &folders).map_err(e)?),
        Request::SpecEdit { repo, id, body, base } => json(repos.get(&repo)?.edit_spec(&id, &body, base.as_deref()).map_err(e)?),
        Request::SpecReview { repo, id } => json(repos.get(&repo)?.review_spec(&id).map_err(e)?),
        Request::SpecDraft { repo, id } => json(repos.get(&repo)?.draft_spec(&id).map_err(e)?),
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
        Request::TermAttach { repo, id, pane, cols, rows, restart } => {
            let attached = repos.get(&repo)?.attach_pane(&id, &pane, cols, rows, restart).map_err(e)?;
            repos.term_agents.own(&pane, &repo, &id);
            json(attached)
        }
        Request::TermWrite { repo, pane, data } => json(repos.get(&repo)?.write_pane(&pane, &data).map_err(e)?),
        Request::TermResize { repo, pane, cols, rows } => json(repos.get(&repo)?.resize_pane(&pane, cols, rows).map_err(e)?),
        Request::MessageSend { repo, id, text, agent, allow_commands, attachments, target, model } => {
            let options = SendOptions { agent, allow_commands: allow_commands.unwrap_or(true), attachments, target, model, account: None, fresh: false, handoff: false, design_set: None };
            json(repos.get(&repo)?.send_message(&id, &text, options).map_err(e)?)
        }
        Request::MessageEditQueued { repo, id, seq, text } => json(repos.get(&repo)?.edit_queued(&id, seq, &text).map_err(e)?),
        Request::MessageReorderQueued { repo, id, seqs } => json(repos.get(&repo)?.reorder_queued(&id, &seqs).map_err(e)?),
        Request::ModelsList { repo } => json(repos.get(&repo)?.models().map_err(e)?),
        Request::ModelsSetDefault { repo, agent, choice } => json(repos.get(&repo)?.set_default_model(&agent, &choice).map_err(e)?),
        Request::AttachPaste { repo, id, png_base64 } => json(repos.get(&repo)?.save_paste(&id, &png_base64).map_err(e)?),
        Request::FeatureDiff { repo, id, path, ignore_whitespace, full, since } => {
            let options = tl_core::ports::DiffOptions { ignore_whitespace: ignore_whitespace.unwrap_or(false), full: full.unwrap_or(false) };
            let app = repos.get(&repo)?;
            json(match since {
                Some(point) => app.diff_since_review(&id, &path, &point, options),
                None => app.file_diff_with(&id, &path, options),
            }
            .map_err(e)?)
        }
        Request::FeatureImage { repo, id, path, old, since } => json(repos.get(&repo)?.file_image(&id, &path, old, since.as_deref()).map_err(e)?),
        Request::ReviewPointGet { repo, id } => json(repos.get(&repo)?.review_point(&id).map_err(e)?),
        Request::ReviewMark { repo, id } => json(repos.get(&repo)?.mark_reviewed(&id).map_err(e)?),
        Request::ReviewFiles { repo, id, since } => json(repos.get(&repo)?.changes_since_review(&id, &since).map_err(e)?),
        Request::FeatureKinds { repo, id } => json(repos.get(&repo)?.change_kinds(&id).map_err(e)?),
        Request::CommitStatus { repo, id } => json(repos.get(&repo)?.commit_status(&id).map_err(e)?),
        Request::CommitDiff { repo, id, path, staged } => json(repos.get(&repo)?.commit_diff(&id, &path, staged).map_err(e)?),
        Request::CommitStage { repo, id, paths } => json(repos.get(&repo)?.stage(&id, &paths).map_err(e)?),
        Request::CommitUnstage { repo, id, paths } => json(repos.get(&repo)?.unstage(&id, &paths).map_err(e)?),
        Request::CommitPart { repo, id, patch, unstage } => json(repos.get(&repo)?.stage_part(&id, &patch, unstage).map_err(e)?),
        Request::CommitDraft { repo, id } => json(repos.get(&repo)?.commit_draft(&id).map_err(e)?),
        Request::CommitCreate { repo, id, message, amend } => json(repos.get(&repo)?.commit(&id, &message, amend).map_err(e)?),
        Request::KeysGet => json(crate::keys::load(&repos.data_dir)),
        Request::KeysSet { bindings } => json(crate::keys::save(&repos.data_dir, &bindings)?),
        Request::ChecksSuggest { repo, id } => json(repos.get(&repo)?.suggest_checks(&id).map_err(e)?),
        Request::ChecksRun { repo, id, command } => json(repos.get(&repo)?.run_checks(&id, &command).map_err(e)?),
        Request::QaVerify { repo, id } => json(repos.get(&repo)?.verify_qa(&id).map_err(e)?),
        Request::ShipOptions { repo, id } => json(repos.get(&repo)?.ship_options(&id).map_err(e)?),
        Request::ShipRun { repo, id, method, text, draft, allow_rules } => json(repos.get(&repo)?.ship_allowing(&id, method, text, draft.unwrap_or(false), &allow_rules.unwrap_or_default()).map_err(e)?),
        Request::WorktreesList { repo } => json(repos.get(&repo)?.worktrees().map_err(e)?),
        Request::WorktreeCheckouts { repo } => {
            let choices = repos.get(&repo)?.checkout_choices().map_err(e)?.into_iter().map(|(path, branch, dirty)| serde_json::json!({ "path": path, "branch": branch, "dirty": dirty })).collect::<Vec<_>>();
            json(choices)
        }
        Request::WorktreeCopy { repo, path, description } => json(repos.get(&repo)?.copy_checkout(&path, &description).map_err(e)?),
        Request::WorktreesKeep { repo, id, keep } => json(repos.get(&repo)?.keep_worktree(&id, keep).map_err(e)?),
        Request::WorktreesRemove { repo, id } => json(repos.get(&repo)?.remove_worktree(&id).map_err(e)?),
        Request::RunsList { repo, feature } => json(repos.get(&repo)?.runs(feature.as_ref(), &crate::prices::load(&repos.data_dir)).map_err(e)?),
        Request::UsagePrices => json(crate::prices::view(&repos.data_dir)),
        Request::WorkFinished { repo } => json(repos.get(&repo)?.finished().map_err(e)?),
        Request::WorkReviewPack { repo, id } => json(repos.get(&repo)?.review_pack(&id).map_err(e)?),
        Request::RepoClone { url, parent } => {
            let path = tl_git::clone_repo(&url, std::path::Path::new(&parent)).map_err(|err| err.to_string())?;
            json(repos.open(&path.to_string_lossy())?.1)
        }
        Request::RepoInit { path } => {
            tl_git::start_repo(std::path::Path::new(&path)).map_err(|err| err.to_string())?;
            json(repos.open(&path)?.1)
        }
        Request::RepoAddOrigin { repo, url } => {
            repos.get(&repo)?.add_origin(url.as_deref()).map_err(e)?;
            Ok(Value::Null)
        }
        Request::IssuesTrackers { repo } => json(repos.get(&repo)?.trackers()),
        Request::IssuesList { repo, source, query } => json(repos.get(&repo)?.issues(source, &query).map_err(e)?),
        Request::IssuesConnect { repo, source, fields } => json(repos.get(&repo)?.connect_tracker(source, &fields).map_err(e)?),
        Request::FeatureFromIssue { repo, issue, from, on, repos: picks } => {
            let app = repos.get(&repo)?;
            start(&app, from, on, picks, || app.feature_from_issue(issue)).map_err(e).and_then(json)
        }
        Request::LinksFind { repo, query } => json(repos.get(&repo)?.find_link(&query).map_err(e)?),
        Request::FeatureFromLink { repo, url } => json(repos.get(&repo)?.feature_from_link(&url).map_err(e)?),
        Request::ReferencesAdd { repo, id, url, title } => json(repos.get(&repo)?.add_reference(&id, &url, title).map_err(e)?),
        Request::ReferencesRemove { repo, id, url } => json(repos.get(&repo)?.remove_reference(&id, &url).map_err(e)?),
        Request::DesignReopen { repo, id } => json(repos.get(&repo)?.reopen_design(&id).map_err(e)?),
        Request::DesignImport { repo, id, image } => json(repos.get(&repo)?.import_design(&id, &image).map_err(e)?),
        Request::DesignFromImage { repo, id, image, note, agent, allow_commands } => {
            let options = SendOptions { agent, allow_commands: allow_commands.unwrap_or(true), ..SendOptions::default() };
            json(repos.get(&repo)?.design_from_image(&id, &image, note.as_deref().unwrap_or_default(), options).map_err(e)?)
        }
        Request::DesignImageReady { repo, id } => json(repos.get(&repo)?.design_image_ready(&id).map_err(e)?),
        Request::DesignImage { repo, id, path } => json(repos.get(&repo)?.design_image(&id, &path).map_err(e)?),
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
            let login = repos.machine.prefs().start_at_login;
            repos.machine.save(prefs)?;
            if login != prefs.start_at_login
                && let Err(err) = crate::login::sync(prefs.start_at_login, &repos.data_dir)
            {
                return Err(tl_core::t!("Couldn’t change the login item: {err}", "로그인 항목을 바꾸지 못했어요: {err}"));
            }
            repos.claude.set(prefs.user_tools);
            repos.claude.set_allow_user_mcp(prefs.allow_user_mcp);
            for app in repos.apps() {
                app.set_parallel_agents(prefs.parallel_agents as usize);
            }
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
        Request::PingsGet => json(repos.pings.view(repos)),
        Request::PingsSave { prefs } => {
            repos.pings.save(prefs)?;
            json(repos.pings.view(repos))
        }
        Request::PingsHook { target, url } => {
            repos.pings.set_hook(target, &url)?;
            json(repos.pings.view(repos))
        }
        Request::PingsTest { target } => json(repos.pings.test(repos, target)?),
        Request::PingsBrief => json(repos.pings.send_brief(repos)),
        Request::CompanionGet => json(repos.companion.view()),
        Request::CompanionSet { enabled, allow_commands, notify, tunnel, muted } => json(repos.companion.update(|p| {
            if let Some(v) = enabled {
                p.enabled = v;
            }
            if let Some(v) = allow_commands {
                p.allow_commands = v;
            }
            if let Some(v) = notify {
                p.notify = v;
            }
            if let Some(v) = tunnel {
                p.tunnel = v;
            }
            if let Some(v) = muted {
                p.muted = v;
            }
        })?),
        Request::CompanionPair { host } => json(repos.companion.pair(&host)?),
        Request::CompanionRevoke { device } => {
            repos.companion.revoke(&device)?;
            json(repos.companion.view())
        }
        Request::CompanionTestPush { device } => json(repos.companion.test_push(&device)?),
        Request::SettingsLocale { lang } => {
            tl_core::i18n::set_korean(lang == "ko");
            let _ = std::fs::write(crate::server::locale_file(&repos.data_dir), &lang);
            json(())
        }
        Request::MapGet { repo } => json(repos.get(&repo)?.feature_map().map_err(e)?),
        Request::MapDraft { repo } => json(repos.get(&repo)?.draft_map().map_err(e)?),
        Request::MapSave { repo, map, drafted } => {
            let app = repos.get(&repo)?;
            let view = app.save_map(&map).map_err(e)?;
            if drafted == Some(true) {
                app.after_map_drafted();
            }
            json(view)
        }
        Request::BlockersFind { repo, text, needs, probes, command, feature } => {
            let app = repos.get(&repo)?;
            let mut needs = needs;
            if let Some(b) = feature.and_then(|id| app.missing_packages(&id, &text)) {
                needs.insert(0, b);
            }
            json(app.find_blockers_for(&text, needs, probes, command.as_deref()))
        }
        Request::MapRunAll { repo, scope } => json(repos.get(&repo)?.run_all(scope).map_err(e)?),
        Request::MapStopAll { repo } => json(repos.get(&repo)?.stop_run_all()),
        Request::MapGetReady { repo, goal, consent } => json(repos.get(&repo)?.get_ready(goal, consent).map_err(e)?),
        Request::MapReadyCancel { repo } => json(repos.get(&repo)?.cancel_ready()),
        Request::MapReadyAnyway { repo } => json(repos.get(&repo)?.ready_anyway()),
        Request::MapReadySettings { repo } => json(repos.get(&repo)?.ready_settings()),
        Request::MapSetReadySettings { repo, settings } => json(repos.get(&repo)?.set_ready_settings(settings).map_err(e)?),
        Request::MapStorage { repo } => json(repos.get(&repo)?.storage()),
        Request::MapSetStorageSettings { repo, settings } => json(repos.get(&repo)?.set_storage_settings(settings).map_err(e)?),
        Request::MapCleanStorage { repo } => {
            let app = repos.get(&repo)?;
            app.clean_storage();
            json(app.storage())
        }
        Request::MapPinRun { repo, run, pinned } => json(repos.get(&repo)?.pin_run(&run, pinned).map_err(e)?),
        Request::MapPhotosTake { repo, screen } => json(repos.get(&repo)?.take_photos(screen.as_deref()).map_err(e)?),
        Request::MapPhotosStop { repo } => json(repos.get(&repo)?.stop_photos()),
        Request::MapTestAccount { repo } => json(repos.get(&repo)?.test_account_view()),
        Request::MapSetTestAccount { repo, account } => json(repos.get(&repo)?.set_test_account(account).map_err(e)?),
        Request::MapPhotosSignIn { repo } => json(repos.get(&repo)?.sign_in_for_photos().map_err(e)?),
        Request::MapPhoto { repo, screen, full } => json(repos.get(&repo)?.screen_photo(&screen, full)),
        Request::MapClearBatch { repo } => json(repos.get(&repo)?.clear_batch()),
        Request::BlockersFix { repo, blocker, fix } => json(repos.get(&repo)?.fix_blocker(blocker, fix as usize).map_err(e)?),
        Request::BlockersAuto { repo, id, on } => json(repos.get(&repo)?.set_blocker_auto(&id, on).map_err(e)?),
        Request::MapRun { repo, screen } => json(repos.get(&repo)?.run_screen_recovering(&screen).map_err(e)?),
        Request::MapRuns { repo, screen, feature } => json(repos.get(&repo)?.screen_runs(&screen, feature.as_ref()).map_err(e)?),
        Request::MapVisual { repo, screen, feature } => json(repos.get(&repo)?.screen_visual(&screen, &feature).map_err(e)?),
        Request::MapCancel { repo, feature, screen } => json(repos.get(&repo)?.cancel_screen_run(feature.as_ref(), &screen)),
        Request::MapCompare { repo, screen, run } => json(repos.get(&repo)?.compare_run(&screen, &run).map_err(e)?),
        Request::QaScreens { repo, id } => json(repos.get(&repo)?.feature_screens(&id).map_err(e)?),
        Request::QaRunScreens { repo, id, screen } => json(repos.get(&repo)?.run_feature_screen_checks(&id, screen.as_deref()).map_err(e)?),
        Request::MapRunFile { repo, run, name } => json(repos.get(&repo)?.run_file(&run, &name).map_err(e)?),
        Request::MapSendBack { repo, screen, run, step, review_thread, to_source_worker } => json(
            repos.get(&repo)?.send_back_evidence(&screen, &run, step as usize, review_thread.as_deref(), to_source_worker.unwrap_or(false)).map_err(e)?,
        ),
        Request::MapPrototype { repo } => json(repos.get(&repo)?.prototype().map_err(e)?),
        Request::MapPrototypeExport { repo, path } => json(repos.get(&repo)?.export_prototype(&path).map_err(e)?),
        Request::MapFollow { repo } => {
            let app = repos.get(&repo)?;
            app.follow_domains();
            app.follow_calls();
            json(app.follow_code().map_err(e)?)
        }
        Request::MapUndoUpdate { repo, id } => json(repos.get(&repo)?.undo_map_update(id).map_err(e)?),
        Request::MapSeenUpdate { repo, id } => json(repos.get(&repo)?.seen_map_update(id).map_err(e)?),
        Request::MapResolveRemoved { repo, screen, remove } => json(repos.get(&repo)?.resolve_removed(&screen, remove).map_err(e)?),
        Request::MapUpdateJourney { repo, screen } => json(repos.get(&repo)?.update_journey(&screen).map_err(e)?),
        Request::MapCheckout { repo } => json(repos.get(&repo)?.checkout_status().map_err(e)?),
        Request::MapUpdateCheckout { repo, auto: Some(true) } => json(repos.get(&repo)?.catch_up_checkout().map_err(e)?),
        Request::MapUpdateCheckout { repo, .. } => json(repos.get(&repo)?.update_checkout().map_err(e)?),
        Request::SetupStarters { repo } => json(repos.get(&repo)?.starters().map_err(e)?),
        Request::SetupAndroid { repo } => json(repos.get(&repo)?.android()),
        Request::SetupWriteStarter { repo, kind, use_on_map } => json(repos.get(&repo)?.write_starter(kind, use_on_map).map_err(e)?),
        Request::ShipDraft { repo, id } => json(repos.get(&repo)?.pr_draft(&id).map_err(e)?),
        Request::PrStatus { repo, id } => json(repos.get(&repo)?.pr_status(&id).map_err(e)?),
        Request::PrFeedback { repo, id } => json(repos.get(&repo)?.pr_feedback(&id).map_err(e)?),
        Request::PrMerge { repo, id, method, auto } => json(repos.get(&repo)?.merge_pr(&id, method, auto).map_err(e)?),
        Request::PrAutoOff { repo, id } => json(repos.get(&repo)?.cancel_auto_merge(&id).map_err(e)?),
        Request::PrReady { repo, id } => json(repos.get(&repo)?.mark_pr_ready(&id).map_err(e)?),
        Request::PrRequestReview { repo, id, reviewer, head } => json(repos.get(&repo)?.request_pr_review(&id, &reviewer, &head).map_err(e)?),
        Request::PrThreads { repo, id } => json(repos.get(&repo)?.pr_threads(&id).map_err(e)?),
        Request::PrReply { repo, id, thread, body } => json(repos.get(&repo)?.pr_reply(&id, thread.as_deref(), &body).map_err(e)?),
        Request::PrResolve { repo, id, thread, resolved } => json(repos.get(&repo)?.pr_resolve(&id, &thread, resolved).map_err(e)?),
        Request::PrReact { repo, id, comment, reaction, on } => json(repos.get(&repo)?.pr_react(&id, &comment, reaction, on).map_err(e)?),
        Request::PrThreadToAgent { repo, id, thread } => json(repos.get(&repo)?.pr_thread_to_agent(&id, &thread).map_err(e)?),
        Request::PrDraftReply { repo, id, thread } => json(repos.get(&repo)?.draft_reply(&id, &thread).map_err(e)?),
        Request::PrDraftReplyStop { repo, id, thread } => json(repos.get(&repo)?.stop_reply_draft(&id, &thread).map_err(e)?),
        Request::FeatureStack { repo, id } => json(repos.get(&repo)?.stack(&id).map_err(e)?),
        Request::StarGet => json(repos.connections.starred()),
        Request::StarGive => json(repos.connections.star()),
        Request::ConnectList => json(repos.connections.list()),
        Request::ConnectStart { service, server } => json(repos.connections.start(service, server.as_deref()).map_err(|err| err.0)?),
        Request::ConnectStatus { id } => json(repos.connections.status(&id)),
        Request::ConnectCancel { id } => {
            repos.connections.cancel(&id);
            json(())
        }
        Request::ConnectUse { service, id } => json(repos.connections.use_found(service, &id).map_err(|err| err.0)?),
        Request::ConnectRegister { service, client_id, client_secret, server } => json(repos.connections.register(service, &client_id, client_secret.as_deref(), server.as_deref()).map_err(|err| err.0)?),
        Request::ConnectDisconnect { service } => json(repos.connections.disconnect(service).map_err(|err| err.0)?),
        Request::HostsList { repo } => json(repos.get(&repo)?.git_hosts()),
        Request::HostsConnect { repo, host, fields } => json(repos.get(&repo)?.connect_host(host, &fields).map_err(e)?),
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
        Request::DesignEditSave { repo, id, round, key, revision, html, edits, timeline } => json(repos.get(&repo)?.save_design_edit(&id, &tl_core::VariantTarget { round, key }, revision, &html, edits, timeline).map_err(e)?),
        Request::DesignBuild { repo, id, since } => json(repos.get(&repo)?.design_build(&id, since)),
        Request::DesignTimeline { repo, id, path } => json(repos.get(&repo)?.design_timeline(&id, &path).map_err(e)?),
        Request::DesignEditsSend { repo, id, round, key, allow_commands } => {
            let options = SendOptions { allow_commands: allow_commands.unwrap_or(true), ..SendOptions::default() };
            json(repos.get(&repo)?.send_design_edits(&id, &tl_core::VariantTarget { round, key }, options).map_err(e)?)
        }
        Request::PreviewPickShot { repo, id, url, width, height } => json(repos.get(&repo)?.pick_shot(&id, &url, width, height).map_err(e)?),
        Request::BrowserGet { repo } => json(repos.get(&repo)?.browser()),
        Request::BrowserAdd { repo, name } => json(repos.get(&repo)?.add_profile(&name).map_err(e)?),
        Request::BrowserRename { repo, profile, name } => json(repos.get(&repo)?.rename_profile(&profile, &name).map_err(e)?),
        Request::BrowserRemove { repo, profile } => json(repos.get(&repo)?.remove_profile(&profile).map_err(e)?),
        Request::BrowserClear { repo, profile } => json(repos.get(&repo)?.clear_profile(&profile).map_err(e)?),
        Request::BrowserSelect { repo, profile } => json(repos.get(&repo)?.select_profile(&profile).map_err(e)?),
        Request::BrowserImport { repo, profile, source, from_profile, domain } => json(repos.get(&repo)?.import_cookies(&profile, &source, from_profile.as_deref(), &domain).map_err(e)?),
        Request::EnvAgents { repo, id, name, on } => json(repos.get(&repo)?.env_agents(id.as_ref(), &name, on).map_err(e)?),
        Request::EnvGet { repo, id } => json(repos.get(&repo)?.env_view(id.as_ref()).map_err(e)?),
        Request::EnvSet { repo, name, source, value } => json(repos.get(&repo)?.env_set(&name, source, &value).map_err(e)?),
        Request::EnvRemove { repo, name } => json(repos.get(&repo)?.env_remove(&name).map_err(e)?),
        Request::EnvFiles { repo, id, files } => json(repos.get(&repo)?.env_files(id.as_ref(), files).map_err(e)?),
        Request::EnvMark { repo, id, name, secret } => json(repos.get(&repo)?.env_mark(id.as_ref(), &name, secret).map_err(e)?),
        Request::EnvNeeds { repo } => json(repos.get(&repo)?.env_needs()),
        Request::EnvLend { repo, keychain, refs } => json(repos.get(&repo)?.env_lend(&keychain, &refs).map_err(e)?),
        Request::PreviewSavePick { repo, id, png_base64 } => json(repos.get(&repo)?.save_pick(&id, &png_base64).map_err(e)?),
        Request::DesignSetPick { repo, id, set } => json(repos.get(&repo)?.pick_design_set(&id, &set).map_err(e)?),
        Request::DesignStart { repo, id, brief, allow_commands, references, set } => {
            let options = SendOptions { allow_commands: allow_commands.unwrap_or(true), attachments: references.unwrap_or_default(), design_set: set, ..SendOptions::default() };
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
        Request::DsGet { repo, set } => json(repos.get(&repo)?.design_set(set.as_deref()).map_err(e)?),
        Request::DsSets { repo, feature } => json(repos.get(&repo)?.design_sets(feature.as_ref())),
        Request::DsSetCreate { repo, name, from } => json(repos.get(&repo)?.create_design_set(&name, &from).map_err(e)?),
        Request::DsSetRename { repo, set, name } => json(repos.get(&repo)?.rename_design_set(&set, &name).map_err(e)?),
        Request::DsSetDelete { repo, set } => json(repos.get(&repo)?.delete_design_set(&set).map_err(e)?),
        Request::DsSetDefault { repo, set } => json(repos.get(&repo)?.default_design_set(&set).map_err(e)?),
        Request::DsSetApp { repo, set, app } => json(repos.get(&repo)?.design_set_app(&set, app.as_deref()).map_err(e)?),
        Request::DsSetNotes { repo, set, notes } => json(repos.get(&repo)?.design_set_notes(&set, &notes).map_err(e)?),
        Request::DsSetSave { repo, set, theme, tokens } => json(repos.get(&repo)?.save_design_set(&set, theme.as_deref(), &tokens).map_err(e)?),
        Request::DsSetExport { repo, set, file } => json(repos.get(&repo)?.export_design_set(&set, &file).map_err(e)?),
        Request::DsSetMap { repo, from, to, token, target } => json(repos.get(&repo)?.map_design_token(&from, &to, &token, target.as_deref()).map_err(e)?),
        Request::DsPresets => json(tl_project::design_presets()),
        Request::DsFork { repo, preset, name } => json(repos.get(&repo)?.fork_design_system(&preset, &name).map_err(e)?),
        Request::DsSave { repo, tokens } => json(repos.get(&repo)?.save_design_tokens(&tokens).map_err(e)?),
        Request::DsImport { repo, file } => json(repos.get(&repo)?.import_design_tokens(&file).map_err(e)?),
        Request::DsFix { repo } => json(repos.get(&repo)?.fix_off_system().map_err(e)?),
        Request::RunStop { repo, id } => json(repos.get(&repo)?.stop_run(&id).map_err(e)?),
        Request::RunCancelResume { repo, id } => json(repos.get(&repo)?.cancel_resume(&id).map_err(e)?),
        Request::ConfluenceConnection => json(repos.confluence.link.connection()),
        Request::ConfluenceConnect { site, email, token } => json(repos.confluence.link.connect_token(&site, &email, &token)?),
        Request::ConfluenceRegister { client_id, client_secret } => json(repos.confluence.link.register(&client_id, &client_secret)?),
        Request::ConfluenceSignin => json(repos.confluence.link.start()?),
        Request::ConfluenceSigninStatus { id } => json(repos.confluence.link.status(&id)),
        Request::ConfluenceSigninCancel { id } => {
            repos.confluence.link.cancel(&id);
            json(())
        }
        Request::ConfluenceDisconnect => json(repos.confluence.link.disconnect()?),
        Request::ConfluenceFind { query } => json(repos.confluence.find(&query)),
        Request::ConfluenceGet { repo } => json(repos.confluence.view(&repos.get(&repo)?)),
        Request::ConfluenceSources { repo, sources } => json(repos.confluence.set_sources(&repos.get(&repo)?, sources)?),
        Request::ConfluenceSync { repo } => json(repos.confluence.sync(&repos.get(&repo)?)?),
        Request::ConfluencePage { repo, path } => json(repos.confluence.page(&repos.get(&repo)?, &path)?),
        Request::ConfluenceFile { repo, page, id } => json(repos.confluence.file(&repos.get(&repo)?, &page, &id)?),
        Request::ConfluenceSave { repo, path, adf, base, title } => json(repos.confluence.save(&repos.get(&repo)?, &path, &adf, base, title.as_deref())?),
        Request::ConfluenceRefresh { repo, path } => json(repos.confluence.refresh(&repos.get(&repo)?, &path)?),
        Request::ConfluenceCreate { repo, parent, title, adf, confirm } => json(repos.confluence.create(&repos.get(&repo)?, &parent, &title, &adf, confirm)?),
        Request::ConfluenceCopyIn { repo, path } => json(repos.confluence.copy_in(&repos.get(&repo)?, &path)?),
        Request::ConfluenceComments { repo, path } => json(repos.confluence.comments(&repos.get(&repo)?, &path)?),
        Request::ConfluenceComment { repo, path, text, reply_to, confirm } => json(repos.confluence.comment(&repos.get(&repo)?, &path, &text, reply_to.as_deref(), confirm)?),
        Request::ConfluenceCommentResolve { repo, path, id, resolved, confirm } => json(repos.confluence.resolve_comment(&repos.get(&repo)?, &path, &id, resolved, confirm)?),
        Request::ConfluencePublish { repo, path, parent, page, title, confirm } => json(repos.confluence.publish(&repos.get(&repo)?, &path, parent.as_deref(), page.as_deref(), title.as_deref(), confirm)?),
        Request::ConfluenceRead { repo, target } => {
            let app = match repo {
                Some(r) => Some(repos.get(&r)?),
                None => None,
            };
            json(repos.confluence.read(app.as_ref(), &target)?)
        }
        Request::LinearGet { repo } => json(repos.linear.view(&repo)),
        Request::LinearSync { repo, force } => {
            let force = force.unwrap_or(false);
            if let Ok(app) = repos.get(&repo) {
                repos.linear.follow(&repo, || crate::linear::facts(&app), force);
            }
            json(repos.linear.sync(&repo, force))
        }
        Request::LinearAuto { repo, team, auto } => {
            let facts = if auto.any() { crate::linear::facts(&repos.get(&repo)?) } else { Vec::new() };
            json(repos.linear.set_auto(&repo, &team, auto, &facts))
        }
        Request::LinearConnect { repo, key } => json(repos.linear.connect(&repo, &key)?),
        Request::LinearDisconnect { repo } => json(repos.linear.disconnect(&repo)?),
        Request::LinearTeams { repo, teams } => json(repos.linear.pick(&repo, teams)?),
        Request::LinearIssue { id } => json(repos.linear.issue(&id)?),
        Request::LinearUpdate { id, patch } => json(repos.linear.update(&id, &patch)?),
        Request::LinearCreate { draft } => json(repos.linear.create(&draft)?),
        Request::LinearComment { issue, body, parent } => json(repos.linear.comment(&issue, &body, parent.as_deref())?),
        Request::LinearCommentEdit { id, body } => json(repos.linear.edit_comment(&id, &body)?),
        Request::LinearCommentDelete { id } => {
            repos.linear.delete_comment(&id)?;
            json(())
        }
        Request::LinearRelate { issue, other, kind } => json(repos.linear.relate(&issue, &other, kind)?),
        Request::LinearUnrelate { issue, relation } => json(repos.linear.unrelate(&issue, &relation)?),
        Request::LinearLinkAdd { issue, url, title } => json(repos.linear.add_link(&issue, &url, title.as_deref())?),
        Request::LinearLinkRemove { issue, attachment } => json(repos.linear.remove_link(&issue, &attachment)?),
        Request::LinearTemplates => json(repos.linear.templates()?),
        Request::NotionConnection => json(repos.notion.link.connection()),
        Request::NotionConnect { token } => json(repos.notion.link.connect_token(&token)?),
        Request::NotionRegister { client_id, client_secret } => json(repos.notion.link.register(&client_id, &client_secret)?),
        Request::NotionSignin => json(repos.notion.link.start()?),
        Request::NotionSigninStatus { id } => json(repos.notion.link.status(&id)),
        Request::NotionSigninCancel { id } => {
            repos.notion.link.cancel(&id);
            json(())
        }
        Request::NotionDisconnect => json(repos.notion.link.disconnect()?),
        Request::NotionRecount => json(repos.notion.link.recount()?),
        Request::NotionSearch { query, cursor } => json(repos.notion.search(&query, cursor.as_deref())),
        Request::NotionGet { repo } => json(repos.notion.view(&repos.get(&repo)?)),
        Request::NotionSources { repo, sources } => json(repos.notion.set_sources(&repos.get(&repo)?, sources)?),
        Request::NotionSync { repo, full } => json(repos.notion.sync(&repos.get(&repo)?, full.unwrap_or(false))?),
        Request::NotionShared { repo } => json(repos.notion.shared(&repos.get(&repo)?)),
        Request::NotionPick { repo, ids } => json(repos.notion.pick(&repos.get(&repo)?, &ids)?),
        Request::NotionSettings { repo, in_repo, keep_in_sync } => json(repos.notion.settings(&repos.get(&repo)?, in_repo, keep_in_sync)?),
        Request::NotionKind { repo, kind, on, place } => json(repos.notion.set_kind(&repos.get(&repo)?, kind, on, place)?),
        Request::NotionPlan { repo, paths } => json(repos.notion.plan(&repos.get(&repo)?, paths.as_deref())?),
        Request::NotionPublish { repo, paths, confirm, wait } => {
            let app = repos.get(&repo)?;
            if wait.unwrap_or(false) && confirm {
                json(repos.notion.publish_wait(&app, &paths)?)
            } else {
                json(repos.notion.publish(&app, paths, confirm)?)
            }
        }
        Request::NotionDiff { repo, path } => json(repos.notion.diff(&repos.get(&repo)?, &path)?),
        Request::NotionResolve { repo, path, how } => json(repos.notion.resolve(&repos.get(&repo)?, &path, how)?),
        Request::NotionLink { repo, path, page } => json(repos.notion.link_page(&repos.get(&repo)?, &path, &page)?),
        Request::NotionUnlink { repo, path } => json(repos.notion.unlink(&repos.get(&repo)?, &path)?),
        Request::NotionPage { repo, path } => json(repos.notion.page(&repos.get(&repo)?, &path)?),
        Request::NotionDatabase { repo, id } => json(repos.notion.database(&repos.get(&repo)?, &id)?),
        Request::NotionSavePage { repo, path, blocks } => json(repos.notion.save_page(&repos.get(&repo)?, &path, blocks)?),
        Request::NotionPush { repo } => {
            let app = repos.get(&repo)?;
            repos.notion.push(&app);
            json(repos.notion.view(&app))
        }
        Request::NotionCreatePage { repo, parent, title, markdown } => json(repos.notion.create_page(&repos.get(&repo)?, &parent, &title, markdown.as_deref().unwrap_or_default())?),
        Request::NotionRead { repo, target } => {
            let app = match repo {
                Some(r) => Some(repos.get(&r)?),
                None => None,
            };
            json(repos.notion.read(app.as_ref(), &target)?)
        }
        Request::DocsGet { repo } => json(repos.get(&repo)?.docs_view().map_err(e)?),
        Request::DocsRead { repo, path } => json(repos.get(&repo)?.read_doc(&path).map_err(e)?),
        Request::DocsSave { repo, path, text, base } => json(repos.get(&repo)?.save_doc(&path, &text, base.as_deref()).map_err(e)?),
        Request::DocsRemove { repo, path } => json(repos.get(&repo)?.remove_doc(&path).map_err(e)?),
        Request::DocsImage { repo, path } => json(repos.get(&repo)?.doc_image(&path).map_err(e)?),
        Request::DocsSearch { repo, query } => json(repos.get(&repo)?.search_docs(&query).map_err(e)?),
        Request::DocsFile { repo, path, kind, screen, purpose } => json(repos.get(&repo)?.place_doc(&path, kind, screen, purpose).map_err(e)?),
        Request::DocsPin { repo, path, op } => json(repos.get(&repo)?.pin_doc(&path, op).map_err(e)?),
        Request::DocsCheck { repo } => json(repos.get(&repo)?.check_docs().map_err(e)?),
        Request::DocsCheckFeature { repo, id } => json(repos.get(&repo)?.check_feature_docs(&id).map_err(e)?),
        Request::DocsRegenerate { repo } => json(repos.get(&repo)?.regenerate_reference().map_err(e)?),
        Request::DocsSitePlan { repo, tool } => json(repos.get(&repo)?.site_plan(tool).map_err(e)?),
        Request::DocsSiteExport { repo, tool, dir } => json(repos.get(&repo)?.export_site(tool, &dir).map_err(e)?),
        Request::ReleaseNotes { repo, since } => json(repos.get(&repo)?.release_notes(since.as_deref()).map_err(e)?),
        Request::ReleaseNotesWrite { repo, notes } => json(repos.get(&repo)?.write_release_notes(&notes).map_err(e)?),
        Request::DocsAsk { repo, question, passages_only } => json(repos.get(&repo)?.ask_docs(&question, passages_only.unwrap_or(false)).map_err(e)?),
        Request::DocsAsked { repo, id } => json(repos.get(&repo)?.asked(&id).map_err(e)?),
        Request::DocsAskStop { repo, id } => json(repos.get(&repo)?.stop_ask(&id).map_err(e)?),
        Request::DocsAskSave { repo, id } => json(repos.get(&repo)?.save_ask(&id).map_err(e)?),
        Request::DocsWikiDraft { repo, path } => json(repos.get(&repo)?.draft_wiki(&path).map_err(e)?),
        Request::DocsGap { repo, area, need } => json(repos.get(&repo)?.draft_gap(&area, need).map_err(e)?),
        Request::DocsReviewed { repo, path } => json(repos.get(&repo)?.mark_doc_reviewed(&path).map_err(e)?),
        Request::DocsUpdate { repo, path } => json(repos.get(&repo)?.update_doc(&path).map_err(e)?),
        Request::DocsSort { repo } => json(repos.get(&repo)?.sort_docs().map_err(e)?),
        Request::DomainsGet { repo } => json(repos.get(&repo)?.domains_view().map_err(e)?),
        Request::DomainsDomain { repo, id, query, method, offset } => json(repos.get(&repo)?.domain_page(&id, query.as_deref().unwrap_or_default(), method.as_deref(), offset.unwrap_or(0)).map_err(e)?),
        Request::DomainsEndpoint { repo, method, path, domain, file } => {
            let app = repos.get(&repo)?;
            let mut detail = app.endpoint_detail(&method, &path, domain.as_deref(), file.as_deref()).map_err(e)?;
            detail.callers = tl_app::api_links::endpoint_callers(&detail.endpoint, &app.link_side(), &crate::api_links::peers(repos, &repo));
            json(detail)
        }
        Request::ApiLinksGet { repo } => json(crate::api_links::view(repos, &repo)?),
        Request::ApiLinksScreen { repo, screen } => json(tl_app::api_links::screen_uses(&repos.get(&repo)?.link_side(), &screen, &crate::api_links::peers(repos, &repo))),
        Request::ApiLinksImpact { repo, id, thread, reference, fresh } => {
            let target = match (id, thread) {
                (Some(id), _) => tl_app::api_links::ImpactTarget::Feature(id),
                (None, Some(thread)) => tl_app::api_links::ImpactTarget::Thread(thread),
                (None, None) => tl_app::api_links::ImpactTarget::Ref(reference.filter(|r| !r.trim().is_empty())),
            };
            json(repos.get(&repo)?.impact(&target, &crate::api_links::peers(repos, &repo), fresh.unwrap_or(false)).map_err(e)?)
        }
        Request::ApiLinksRescan { repo } => {
            repos.get(&repo)?.rescan_calls();
            json(crate::api_links::view(repos, &repo)?)
        }
        Request::DomainsSource { repo, path, line } => json(repos.get(&repo)?.domain_source(&path, line).map_err(e)?),
        Request::DomainsSearch { repo, query, limit } => json(repos.get(&repo)?.search_domains(&query, limit.unwrap_or(20))),
        Request::DomainsEdit { repo, edit } => json(repos.get(&repo)?.edit_domains(&edit).map_err(e)?),
        Request::DomainsRescan { repo } => json(repos.get(&repo)?.rescan_domains().map_err(e)?),
        Request::DomainsSeen { repo, id } => json(repos.get(&repo)?.seen_domain_update(id).map_err(e)?),
        Request::RulesGet { repo } => json(repos.get(&repo)?.rules_view().map_err(e)?),
        Request::RulesRead { repo, path } => json(repos.get(&repo)?.rules_read(&path).map_err(e)?),
        Request::RulesConsent { repo, folder, allow } => json(repos.get(&repo)?.rules_consent(&folder, allow).map_err(e)?),
        Request::RulesConsentAll { repo, folders, allow } => json(repos.get(&repo)?.rules_consent_all(&folders, allow).map_err(e)?),
        Request::RulesDismiss { repo, id } => json(repos.get(&repo)?.rules_dismiss(&id).map_err(e)?),
        Request::RulesRepoint { repo, id } => json(repos.get(&repo)?.rules_repoint(&id).map_err(e)?),
        Request::RulesSettle { repo, id } => json(repos.get(&repo)?.rules_settle(&id).map_err(e)?),
        Request::RulesHere { repo, area, screen, doc, feature } => json(repos.get(&repo)?.rules_here(area.as_deref(), screen.as_deref(), doc.as_deref(), feature.as_ref()).map_err(e)?),
        Request::RulesSummarise { repo, path } => json(repos.get(&repo)?.rules_summarise(&path).map_err(e)?),
        Request::RulesDraft { repo } => json(repos.get(&repo)?.rules_draft().map_err(e)?),
        Request::RulesEnforce { repo } => enforce(repos.get(&repo)?.enforce_view()),
        Request::RulesCheckSave { repo, check } => enforce(repos.get(&repo)?.save_check(check)),
        Request::RulesCheckRemove { repo, id } => enforce(repos.get(&repo)?.remove_check(&id)),
        Request::RulesCheckId { repo, rule } => json(repos.get(&repo)?.check_id(&rule)),
        Request::RulesCheckSuggest { repo, rule } => {
            repos.get(&repo)?;
            json(tl_core::rule_checks::suggest(&rule))
        }
        Request::RulesHooks { repo, on } => {
            let cli = crate::cli::bundled().map(|p| p.to_string_lossy().into_owned());
            enforce(repos.get(&repo)?.set_rule_hooks(on, cli.as_deref()))
        }
        Request::RulesCorrectionAccept { repo, id, layer, line } => enforce(repos.get(&repo)?.accept_correction(&id, layer, line.as_deref())),
        Request::RulesCorrectionDismiss { repo, id } => enforce(repos.get(&repo)?.dismiss_correction(&id)),
        Request::RulesCorrectionName { repo, id } => enforce(repos.get(&repo)?.name_correction(&id)),
        Request::DecisionsGet { repo } => json(repos.get(&repo)?.decisions_view().map_err(e)?),
        Request::DecisionsAccept { repo, draft } => json(repos.get(&repo)?.accept_decision(draft).map_err(e)?),
        Request::DecisionsDismiss { repo, id } => json(repos.get(&repo)?.dismiss_decision(&id).map_err(e)?),
        Request::DecisionsStatus { repo, path, status } => json(repos.get(&repo)?.set_decision_status(&path, status).map_err(e)?),
        Request::ContextGet { repo, query, budget } => json(repos.get(&repo)?.context(&query, budget).map_err(e)?),
        Request::ContextPointer { repo } => {
            let app = repos.get(&repo)?;
            json(app.rules_context_on_start().then(|| app.context_pointer()))
        }
        Request::ContextHookGet { repo } => {
            let app = repos.get(&repo)?;
            let mut hook = crate::context_hook::status(&repos.data_dir, &app.repo().to_string_lossy());
            hook.on = app.rules_context_on_start();
            json(hook)
        }
        Request::ContextHookPlan { repo } => json(crate::context_hook::plan(&repos.data_dir, &repos.get(&repo)?.repo().to_string_lossy())?),
        Request::ContextOnStart { repo, on, consent } => {
            let app = repos.get(&repo)?;
            let hook = crate::context_hook::set(&repos.data_dir, &app.repo().to_string_lossy(), on, consent.as_deref())?;
            app.set_rules_context_on_start(on).map_err(e)?;
            json(hook)
        }
        Request::TidyGet { repo } => json(repos.get(&repo)?.tidy_view().map_err(e)?),
        Request::TidyRun { repo } => json(repos.get(&repo)?.tidy().map_err(e)?),
        Request::TidyAccept { repo, ids } => json(repos.get(&repo)?.accept_tidy(&ids).map_err(e)?),
        Request::TidyReject { repo, ids } => json(repos.get(&repo)?.reject_tidy(&ids).map_err(e)?),
        Request::DocsStart { repo } => json(repos.get(&repo)?.start_docs().map_err(e)?),
        Request::SearchAll { repo, query } => json(repos.get(&repo)?.search_all(&query).map_err(e)?),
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
        Request::SessionRewind { repo, id, seq, chat, files, paths } => json(repos.get(&repo)?.rewind_files(&id, seq, chat, files, paths).map_err(e)?),
        Request::SessionUndoRewind { repo, id } => json(repos.get(&repo)?.undo_rewind(&id).map_err(e)?),
        Request::SessionFork { repo, id, seq } => json(repos.get(&repo)?.fork(&id, seq).map_err(e)?),
        Request::TaskStop { repo, id, task } => json(repos.get(&repo)?.stop_task(&id, &task).map_err(e)?),
        Request::SessionsList { repo, query } => json(repos.get(&repo)?.agent_sessions(&query).map_err(e)?),
        Request::SessionsGet { repo, agent, id, around } => json(repos.get(&repo)?.agent_session(&agent, &id, around).map_err(e)?),
        Request::SessionsSearch { search } => json(repos.session_search.search(repos, search)?),
        Request::SessionsReindex => json(repos.session_search.reindex()?),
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
        Request::RemoteApps => {
            let installed = tl_core::ports::Processes::installed_apps(repos.processes());
            json(tl_checks::REMOTE_APPS.iter().copied().filter(|a| installed.contains(a)).collect::<Vec<_>>())
        }
        Request::RemoteList => json(repos.remotes.list()),
        Request::RemoteTest { alias } => json(repos.remotes.test(&alias)?),
        Request::RemoteAdd { alias } => json(repos.remotes.add(&alias)?),
        Request::RemoteRemove { alias } => json(repos.remotes.remove(&alias)?),
        Request::RemoteConnect { alias } => json(repos.remotes.connect(&alias)?),
        Request::RemoteDisconnect { alias } => json(repos.remotes.disconnect(&alias)?),
        Request::RemoteRecent { alias } => json(repos.remotes.recent(&alias)?),
        Request::ResourcesGet { full } => json(repos.monitor.view(repos, full.unwrap_or(false))),
        Request::ResourcesStop { repo, id } => json(repos.get(&repo)?.stop_resource(&id).map_err(e)?),
        Request::ResourcesWake { repo, id } => json(repos.get(&repo)?.wake(&id).map_err(e)?),
        Request::MemoryGet => json(repos.monitor.memory(repos)),
        Request::ResourcesSleepIdle => json(repos.apps().iter().map(|a| a.sleep_idle(60_000)).sum::<usize>()),
        Request::PortsGet { repo, id } => json(tl_app::resources::ports_view(&repos.apps(), std::process::id()).only(repo.as_deref(), id.as_ref())),
        Request::PortsStop { repo, id, pid, port } => json(tl_app::resources::stop_port(&repos.apps(), std::process::id(), &repo, id.as_ref(), pid, port).map_err(e)?),
        Request::CrashList => json(crate::crashes::list(&repos.data_dir, &repos.repo_names())),
        Request::CrashDelete { id } => json(crate::crashes::delete(&repos.data_dir, &id)?),
        Request::CrashClear => json(crate::crashes::clear(&repos.data_dir)?),
        Request::CloudProviders { repo } => json(repos.get(&repo)?.cloud_providers()),
        Request::CloudStart { repo, id, provider, idle_min } => json(repos.get(&repo)?.start_cloud(&id, &provider, idle_min).map_err(e)?),
        Request::CloudStop { repo, id } => json(repos.get(&repo)?.stop_cloud(&id).map_err(e)?),
        Request::CloudResume { repo, id } => json(repos.get(&repo)?.resume_cloud(&id).map_err(e)?),
        Request::CloudBack { repo, id } => json(repos.get(&repo)?.bring_back(&id).map_err(e)?),
        Request::CloudRemove { repo, id } => json(repos.get(&repo)?.remove_cloud(&id).map_err(e)?),
        Request::CloudInstall { repo, id, agent } => json(repos.get(&repo)?.cloud_install_agent(&id, &agent).map_err(e)?),
        Request::CloudShell { repo, id } => json(repos.get(&repo)?.cloud_shell(&id).map_err(e)?),
        Request::ComputerGate { repo, id, app } => json(repos.get(&repo)?.computer_gate(&id, &app).map_err(e)?),
        Request::ComputerRecord { repo, id, run, app, action, name, ok, detail, shot, ms } => {
            let step = tl_app::computer::ComputerStep { app, action, name, ok, detail, shot, ms };
            json(repos.get(&repo)?.computer_record(&id, &run, step).map_err(e)?)
        }
        Request::ComputerAnswer { repo, id, app, answer } => json(repos.get(&repo)?.computer_answer(&id, &app, answer).map_err(e)?),
        Request::ComputerAlways { repo } => json(repos.get(&repo)?.computer_always()),
        Request::ComputerForget { repo, app } => json(repos.get(&repo)?.computer_forget(&app).map_err(e)?),
        Request::BotsGet => json(repos.bots()?.view()),
        Request::BotsSave { settings } => json(repos.bots()?.save(settings).map_err(e)?),
        Request::BotsConnect { kind, fields } => json(repos.bots()?.connect(kind, &fields).map_err(e)?),
        Request::BotsDecide { id, start } => json(repos.bots()?.decide(&id, start).map_err(e)?),
        Request::AgentsClis => json(repos.clis.views()),
        Request::AgentsSave { spec, editing } => json(repos.clis.save(spec, editing.as_deref())?),
        Request::AgentsRemove { agent } => json(repos.clis.remove(&agent)?),
        Request::AgentsTry { spec, repo } => {
            let (trial, run) = repos.clis.try_spec_run(spec);
            if let (Some(run), Some(app)) = (run, repo.and_then(|r| repos.get(&r).ok())) {
                app.note_side_run(tl_core::housekeeping::SideKind::AgentTrial, &run.agent, run.started_ms, run.duration_ms, trial.ok, run.cost_usd);
            }
            json(trial)
        }
        Request::AgentsUpdates { refresh } => json(repos.clis.updates(refresh.unwrap_or(false))),
        Request::AgentsUpdate { agent } => json(repos.clis.update(&agent)?),
        Request::PluginsList => json(repos.plugins.list()),
        Request::PluginsAdd { folder } => json(repos.plugins.add(std::path::Path::new(&folder))?),
        Request::PluginsAddExample => json(repos.plugins.add_example()?),
        Request::PluginsEnable { id, enabled } => json(repos.plugins.set_enabled(&id, enabled)?),
        Request::PluginsRemove { id } => json(repos.plugins.remove(&id)?),
        Request::PluginsRun { id, command, repo, feature } => json(repos.plugins.run(&id, &command, repo, feature)?),
        Request::PluginHello { .. } | Request::PluginPanel { .. } => Err(t!("Only a plugin's own connection can do that.", "플러그인 자신의 연결에서만 할 수 있어요.")),
        Request::AutomationsList { repo } => json(repos.get(&repo)?.automations(repos.agents_at_once()).map_err(e)?),
        Request::AutomationSave { repo, automation } => {
            let app = repos.get(&repo)?;
            app.save_automation(&automation).map_err(e)?;
            json(app.automations(repos.agents_at_once()).map_err(e)?)
        }
        Request::AutomationDelete { repo, id } => {
            let app = repos.get(&repo)?;
            app.delete_automation(&id).map_err(e)?;
            json(app.automations(repos.agents_at_once()).map_err(e)?)
        }
        Request::AutomationSetOn { repo, id, on } => {
            let app = repos.get(&repo)?;
            app.set_automation_on(&id, on).map_err(e)?;
            json(app.automations(repos.agents_at_once()).map_err(e)?)
        }
        Request::AutomationRun { repo, id } => {
            let app = repos.get(&repo)?;
            app.run_automation_now(&id).map_err(e)?;
            json(app.automations(repos.agents_at_once()).map_err(e)?)
        }
        Request::WorkerStart { repo, parent, task, title, agent, from, after, input_from, read_only } => {
            let req = tl_app::orchestration::WorkerRequest { title, task, agent, from, after: after.unwrap_or_default(), input_from, read_only: read_only.unwrap_or(false) };
            json(repos.get(&repo)?.start_worker(&parent, req).map_err(e)?)
        }
        Request::TermNew { repo, id, agent, title } => {
            let pane = repos.get(&repo)?.new_pane(&id, agent, title.as_deref()).map_err(e)?;
            repos.term_agents.own(&pane, &repo, &id);
            repos.term_layout_changed(&repo, &id);
            json(pane)
        }
        Request::TermSplit { repo, id, pane, dir, agent } => {
            let new = repos.get(&repo)?.split_pane(&id, pane.as_deref(), dir, agent).map_err(e)?;
            repos.term_agents.own(&new, &repo, &id);
            repos.term_layout_changed(&repo, &id);
            json(new)
        }
        Request::TermClose { repo, id, pane } => {
            let layout = repos.get(&repo)?.close_pane(&id, &pane).map_err(e)?;
            repos.term_layout_changed(&repo, &id);
            json(layout)
        }
        Request::TermRename { repo, id, pane, title } => {
            let layout = repos.get(&repo)?.rename_pane(&id, &pane, title.as_deref()).map_err(e)?;
            repos.term_layout_changed(&repo, &id);
            json(layout)
        }
        Request::QuickList { repo, id } => json(repos.get(&repo)?.quick_commands(id.as_ref()).map_err(e)?),
        Request::QuickSave { repo, command, name } => json(repos.get(&repo)?.save_quick_command(name.as_deref(), &command).map_err(e)?),
        Request::QuickRemove { repo, id } => json(repos.get(&repo)?.remove_quick_command(&id).map_err(e)?),
        Request::WorkersGet { repo, id } => json(repos.get(&repo)?.workers(&id).map_err(e)?),
        Request::WorkerChanges { repo, parent, worker } => {
            let (snapshot, diff) = repos.get(&repo)?.worker_changes(&parent, &worker).map_err(e)?;
            json(serde_json::json!({ "snapshot": snapshot, "diff": diff }))
        }
        Request::WorkerApply { repo, parent, worker, snapshot } => json(repos.get(&repo)?.apply_worker_changes(&parent, &worker, &snapshot).map_err(e)?),
        Request::WorkerAsk { repo, id, question, timeout_s } => {
            let wait = std::time::Duration::from_secs(u64::from(timeout_s.unwrap_or(600).clamp(1, 3600)));
            json(tl_api::AskAnswer { answer: repos.get(&repo)?.ask(&id, &question, wait).map_err(e)? })
        }
        Request::WorkerReply { repo, id, answer } => json(repos.get(&repo)?.reply(&id, &answer).map_err(e)?),
        Request::MailSend { repo, from, to, kind, text, reply_to } => json(repos.get(&repo)?.send_mail(from.as_ref(), &to, kind, &text, reply_to).map_err(e)?),
        Request::MailAsk { repo, from, to, text, timeout_s } => {
            let wait = std::time::Duration::from_secs(u64::from(timeout_s.unwrap_or(600).min(3600)));
            let (mail, answer) = repos.get(&repo)?.ask_agent(&from, to.as_ref(), &text, wait).map_err(e)?;
            json(tl_api::MailAsked { mail, answer })
        }
        Request::MailInbox { repo, id, read } => json(repos.get(&repo)?.inbox(&id, read.unwrap_or(false)).map_err(e)?),
        Request::GateOpen { repo, id, question, options, timeout_s } => {
            let wait = std::time::Duration::from_secs(u64::from(timeout_s.unwrap_or(600).min(3600)));
            let (gate, choice) = repos.get(&repo)?.open_gate(&id, &question, &options, wait).map_err(e)?;
            json(tl_api::GateOpened { gate, choice })
        }
        Request::GateResolve { repo, id, choice, note } => json(repos.get(&repo)?.resolve_gate(&id, &choice, note.as_deref()).map_err(e)?),
        Request::LeadNote { repo, id, text } => json(repos.get(&repo)?.lead_note(&id, &text).map_err(e)?),
        Request::WorkersStop { repo, id } => json(repos.get(&repo)?.stop_all(&id).map_err(e)?),
        Request::AttemptsStart { repo, id, attempts, task } => json(repos.get(&repo)?.start_attempts(&id, task.as_deref(), &attempts).map_err(e)?),
        Request::AttemptsGet { repo, id } => json(repos.get(&repo)?.attempts(&id).map_err(e)?),
        Request::AttemptsDiff { repo, id, attempt } => json(repos.get(&repo)?.attempt_diff(&id, &attempt).map_err(e)?),
        Request::AttemptsCompare { repo, id, agent } => json(repos.get(&repo)?.compare_attempts(&id, agent.as_deref()).map_err(e)?),
        Request::AttemptsPick { repo, id, winner, keep } => json(repos.get(&repo)?.pick_attempt(&id, winner.as_ref(), &keep.unwrap_or_default()).map_err(e)?),
        Request::HandoffDraft { repo, id, agent } => json(repos.get(&repo)?.handoff_draft(&id, agent.as_deref()).map_err(e)?),
        Request::HandoffSend { repo, id, note, agent, stop, model } => json(repos.get(&repo)?.hand_off(&id, agent.as_deref(), &note, stop.unwrap_or(true), model).map_err(e)?),
        Request::TermRead { repo, pane, after } => {
            let (text, running, exit_code, end) = repos.get(&repo)?.read_pane(&pane, after).map_err(e)?;
            json(tl_api::TermText { text, running, exit_code, end })
        }
        Request::CliStatus => json(crate::cli::status()),
        Request::CliInstall => json(crate::cli::install()?),
        Request::CliUninstall => json(crate::cli::uninstall()?),
        Request::McpClients => json(crate::agent_links::list(&repos.data_dir)),
        Request::McpConnect { client } => json(crate::agent_links::connect(&repos.data_dir, &client)?),
        Request::McpDisconnect { client } => json(crate::agent_links::disconnect(&repos.data_dir, &client)?),
        Request::ToolsHubGet { repo } => json(crate::tools_hub::view(&repos.data_dir, repo.as_deref().map(std::path::Path::new))),
        Request::ToolsHubPlan { change } => json(crate::tools_hub::plan(&repos.data_dir, &change)?),
        Request::ToolsHubApply { change, repo } => {
            crate::tools_hub::apply(&repos.data_dir, &change)?;
            json(crate::tools_hub::view(&repos.data_dir, repo.as_deref().map(std::path::Path::new)))
        }
        Request::ToolsHubUndo { repo } => {
            crate::tools_hub::undo(&repos.data_dir)?;
            json(crate::tools_hub::view(&repos.data_dir, repo.as_deref().map(std::path::Path::new)))
        }
        Request::ToolsHubSkillReview { source } => json(crate::tools_hub::review(&repos.data_dir, &source)?),
        Request::ToolsHubSkillInstall { review, agents, repo } => {
            crate::tools_hub::install(&repos.data_dir, &review, &agents, repo.as_deref().map(std::path::Path::new))?;
            json(crate::tools_hub::view(&repos.data_dir, repo.as_deref().map(std::path::Path::new)))
        }
        Request::ToolsHubSkillExport { paths, dest, zip } => json(crate::tools_hub::export(&paths, &dest, zip)?),
        Request::TermAgentsList => json(repos.term_agents_list()),
        Request::TermAgentReport { pane, agent, event, prompt, message, kind } => {
            repos.term_agent_report(&pane, &agent, &tl_core::term_agent::HookCall { event, prompt, message, kind })?;
            json(())
        }
        Request::AgentBrowserGet { repo, id } => {
            let preview = browser_preview(repos, &repo, &id, false)?;
            json(repos.browsers.state(&repo, id.as_str(), &preview))
        }
        Request::AgentBrowserRun { repo, id, cmd, you } => {
            let start = matches!(&cmd, tl_core::agent_browser::BrowserCmd::Open { url: None });
            let mut preview = browser_preview(repos, &repo, &id, start)?;
            if repos.browsers.preview_cookies(&repo) {
                preview.cookies = repos.get(&repo)?.preview_cookies();
            }
            let by = if you.unwrap_or(false) { tl_core::agent_browser::BrowserActor::You } else { tl_core::agent_browser::BrowserActor::Agent };
            json(repos.browsers.run(&repo, id.as_str(), &cmd, by, &preview)?)
        }
        Request::AgentBrowserInput { repo, id, input } => json(repos.browsers.input(&repo, id.as_str(), &input)?),
        Request::AgentBrowserControl { repo, id, you } => {
            repos.browsers.control(&repo, id.as_str(), you);
            json(())
        }
        Request::AgentBrowserFrame { repo, id, after } => json(repos.browsers.frame(&repo, id.as_str(), after)),
        Request::AgentBrowserProbe { repo, id, x, y, deep } => json(repos.browsers.probe(&repo, id.as_str(), x, y, deep.unwrap_or(false))?),
        Request::AgentBrowserPins { repo, id } => {
            let notes = repos.get(&repo)?.open_app_notes(&id);
            json(repos.browsers.pins(&repo, id.as_str(), &notes))
        }
        Request::AppNotesGet { repo, id } => json(repos.get(&repo)?.app_notes(&id).map_err(e)?),
        Request::AppNotesAdd { repo, id, mut note } => {
            if note.surface == tl_core::app_notes::NoteSurface::Browser && note.png_base64.is_none() {
                note.png_base64 = repos.browsers.crop(&repo, id.as_str(), &note.anchor);
            }
            notes_changed(repos, &repo, &id, repos.get(&repo)?.add_app_note(&id, note).map_err(e)?)
        }
        Request::AppNotesResolve { repo, id, note, resolved } => notes_changed(repos, &repo, &id, repos.get(&repo)?.resolve_app_note(&id, note, resolved).map_err(e)?),
        Request::AppNotesRemove { repo, id, note } => notes_changed(repos, &repo, &id, repos.get(&repo)?.remove_app_note(&id, note).map_err(e)?),
        Request::AppNotesSend { repo, id, notes } => notes_changed(repos, &repo, &id, repos.get(&repo)?.send_app_notes(&id, notes.as_deref()).map_err(e)?),
        Request::AppNotesShot { repo, id, note } => json(repos.get(&repo)?.app_note_shot(&id, note).map_err(e)?),
        Request::AgentBrowserPreviewCookies { repo, id, on } => {
            repos.browsers.set_preview_cookies(&repo, on)?;
            let preview = browser_preview(repos, &repo, &id, false)?;
            json(repos.browsers.state(&repo, id.as_str(), &preview))
        }
        Request::DeviceGet { repo, id, look } => {
            let dir = repos.get(&repo)?.files_dir(&id).map_err(e)?;
            let mut state = repos.devices.state(&repo, id.as_str(), &dir, look.unwrap_or(false));
            if let Some(d) = state.attached.as_ref().filter(|d| look.unwrap_or(false) && (d.platform == tl_core::device::DevicePlatform::Android || state.can.input)) {
                state.stream = tl_project::device_video_stream(&d.id);
            }
            json(state)
        }
        Request::DeviceRun { repo, id, cmd, you } => {
            let dir = repos.get(&repo)?.files_dir(&id).map_err(e)?;
            let by = if you.unwrap_or(false) { tl_core::agent_browser::BrowserActor::You } else { tl_core::agent_browser::BrowserActor::Agent };
            json(repos.devices.run(&repo, id.as_str(), &cmd, by, &dir)?)
        }
        Request::DeviceInput { repo, id, input } => json(repos.devices.input(&repo, id.as_str(), &input)?),
        Request::DeviceControl { repo, id, you } => {
            repos.devices.control(&repo, id.as_str(), you);
            json(())
        }
        Request::DeviceFrame { repo, id, after } => json(repos.devices.frame(&repo, id.as_str(), after)),
        Request::CaptureGet { repo } => json(repos.capture_view(&repo)?),
        Request::CaptureSet { repo, settings, consent } => json(repos.capture_set(&repo, settings, consent.as_deref())?),
        Request::CaptureCollect { repo } => {
            repos.get(&repo)?.collect(true);
            json(repos.capture_view(&repo)?)
        }
        Request::CaptureForget { repo } => {
            repos.get(&repo)?.forget_capture().map_err(e)?;
            json(repos.capture_view(&repo)?)
        }
        Request::CaptureLive => json(repos.capture_live()),
        Request::CaptureReport { repo, worktree, cwd, agent, session, event, branch, prompt, message, kind, file, at_ms } => {
            repos.capture_report(crate::capture::Report { repo, worktree, cwd, agent, session, event, branch, prompt, message, kind, file, at_ms })?;
            json(())
        }
        Request::ThreadsList { repo } => json(repos.get(&repo)?.work_threads()),
        Request::ThreadsGet { repo, id } => json(repos.get(&repo)?.work_thread(&id).map_err(e)?),
        Request::ThreadsFind { repo, query } => json(repos.get(&repo)?.find_threads(&query)),
        Request::ThreadsAdopt { repo, id } => json(repos.get(&repo)?.adopt_thread(&id).map_err(e)?),
        Request::CiList { repo, refresh } => {
            let app = repos.get(&repo)?;
            if refresh.unwrap_or(false) {
                app.poll_ci(true);
            }
            json(app.ci_view())
        }
        Request::CiGet { repo, pr } => json(repos.get(&repo)?.ci_detail(&pr).map_err(e)?),
        Request::CiSend { repo, pr } => json(repos.ci_send(&repo, &pr)?),
        Request::CiSet { repo, settings } => json(repos.get(&repo)?.set_ci_settings(settings).map_err(e)?),
        Request::ReportGet { repo, period, all, from, to } => json(repos.report(&repo, period, all.unwrap_or(false), from.as_deref(), to.as_deref())?),
        Request::ReportSettings { repo } => json(repos.get(&repo)?.report_settings()),
        Request::ReportSet { repo, settings } => json(repos.get(&repo)?.set_report_settings(settings).map_err(e)?),
        Request::ReportMark { repo, to_ms } => json(repos.get(&repo)?.mark_reported(to_ms).map_err(e)?),
        Request::ReportPolish { repo, markdown } => json(repos.get(&repo)?.polish_report(&markdown).map_err(e)?),
        Request::AgentHooksStatus => json(crate::agent_hooks::status()),
        Request::AgentHooksPlan { agents } => json(crate::agent_hooks::plan(&repos.data_dir, agents.as_deref())?),
        Request::AgentHooksInstall { agents, consent } => json(crate::agent_hooks::install(&repos.data_dir, agents.as_deref(), consent.as_deref())?),
        Request::AgentHooksTrust => json(crate::agent_hooks::trust()?),
        Request::AgentHooksUninstall { agents } => json(crate::agent_hooks::uninstall(agents.as_deref())?),
    }
}

/// Answers with the notes and tells every pane that shows them.
fn notes_changed(repos: &Repos, repo: &str, id: &tl_core::FeatureId, view: tl_core::app_notes::AppNotesView) -> Result<serde_json::Value, String> {
    repos.browsers.changed(repo, id.as_str());
    json(view)
}

/// The feature's preview for its browser; `start` runs it first when it's set up and stopped, and waits for it to answer.
fn browser_preview(repos: &Repos, repo: &str, id: &tl_core::FeatureId, start: bool) -> Result<tl_browser::Preview, String> {
    let app = repos.get(repo)?;
    let mut view = app.preview(id).map_err(|e| e.to_string())?;
    if start && view.configured && !view.ready {
        if !view.process.as_ref().is_some_and(|p| p.running) {
            view = app.start_preview(id).map_err(|e| e.to_string())?;
        }
        let started = std::time::Instant::now();
        while !view.ready && started.elapsed() < std::time::Duration::from_secs(90) {
            if view.process.as_ref().is_some_and(|p| !p.running) {
                let tail: Vec<&str> = view.process.as_ref().map(|p| p.output.lines().rev().take(5).collect()).unwrap_or_default();
                return Err(t!(
                    "The preview stopped before it answered at {}:\n{}",
                    "미리보기가 {}에서 응답하기 전에 멈췄어요:\n{}",
                    view.url,
                    tail.into_iter().rev().collect::<Vec<_>>().join("\n")
                ));
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
            view = app.preview(id).map_err(|e| e.to_string())?;
        }
    }
    let url = Some(view.url.clone()).filter(|u| !u.trim().is_empty() && view.configured);
    Ok(tl_browser::Preview { url, running: view.ready, configured: view.configured, cookies: Vec::new() })
}

/// Starts a new feature from a branch, a commit, or on top of another feature.
fn start(app: &tl_app::App, from: Option<String>, on: Option<tl_core::FeatureId>, picks: Option<Vec<tl_core::project::RepoPick>>, create: impl FnOnce() -> tl_app::AppResult<tl_core::FeatureView>) -> tl_app::AppResult<tl_core::FeatureView> {
    let plans = app.check_picks(picks.unwrap_or_default())?;
    let feature = match on {
        Some(parent) => {
            app.can_stack_on(&parent)?;
            let feature = create()?;
            app.stack_on(&feature.id, &parent)
        }
        None => {
            let from = app.branch_from(from.as_deref())?;
            let feature = create()?;
            app.start_from(&feature.id, from)
        }
    }?;
    if plans.is_empty() { Ok(feature) } else { app.plan_repos(&feature.id, plans) }
}

/// Opens Terminal on the agent's sign-in for one account. The command names a folder, never a secret.
fn sign_in(repos: &Repos, agent: &str, account: &str) -> Result<tl_api::AccountSignIn, String> {
    let cmd = repos.usage.sign_in_command(agent, account).map_err(|err| err.to_string())?;
    let opened = tl_core::ports::Processes::open_terminal(repos.processes(), &cmd.dir, Some(&cmd.command));
    Ok(tl_api::AccountSignIn { agent: agent.into(), account: account.into(), command: cmd.command, opened: opened.is_ok(), error: opened.err().map(|err| err.to_string()) })
}
