use anyhow::{Error, Result};
use colored::Colorize;
use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};

use crate::utils::fmt_print::{FmtPrint, FmtPrintCaller};

use super::extended_semver::ExSemVer;
use super::meta::MetaResult;
use super::permissions::PermissionLevel;

#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub struct Info {
    pub name: String,
    pub scope: String,

    pub target: InfoDiff,
    pub local: Option<InfoDiff>,
    pub online: Option<InfoDiff>,

    // pub package: Option<Package>,
    // pub software: Option<Software>,
    pub meta: Option<MetaResult>,
}

// 线上与本地的差异点
#[derive(Serialize, Deserialize, PartialEq, Clone, Debug)]
pub struct InfoDiff {
    pub version: String,
    pub authors: Vec<String>,
}

impl Default for InfoDiff {
    fn default() -> Self {
        Self {
            version: "0.0.0.0".to_string(),
            authors: vec![],
        }
    }
}

pub struct UpdateInfo {
    pub name: String,
    pub scope: String,
    pub from_version: String,
    pub to_version: String,
}

impl Display for UpdateInfo {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        writeln!(
            f,
            "  {scope}/{name}    ({from_version} → {to_version})",
            scope = &self.scope.cyan().italic(),
            name = &self.name.cyan().bold(),
            from_version = &self.from_version.yellow(),
            to_version = &self.to_version.green()
        )
    }
}

impl UpdateInfo {
    pub fn format_success(&self) -> String {
        format!(
            "Success:Package '{scope}/{name}' updated successfully from '{from_ver}' to '{to_ver}'",
            scope = &self.scope,
            name = &self.name,
            from_ver = &self.from_version,
            to_ver = &self.to_version
        )
    }
    pub fn format_failure(&self, e: Error) -> String {
        format!(
            "Error:Failed to update '{scope}/{name}' from '{from_ver}' to '{to_ver}' : {e}",
            scope = &self.scope,
            name = &self.name,
            from_ver = &self.from_version,
            to_ver = &self.to_version
        )
    }
}

impl Info {
    pub fn get_common_tips(&self, fmt_caller: &FmtPrintCaller) -> Result<(String, String)> {
        // 更新提示
        let has_installed = self.local.is_some();

        let target_ver = &self.target.version;
        let local_ver = self.local.as_ref().map(|l| &l.version);
        let online_ver = self.online.as_ref().map(|o| &o.version);

        let has_update = match (&local_ver, &online_ver) {
            (Some(local), Some(online)) => ExSemVer::parse(local)? < ExSemVer::parse(online)?,
            _ => false,
        };

        let version_tip = match fmt_caller {
            FmtPrintCaller::Info => match (has_installed, has_update, online_ver, local_ver) {
                (false, _, Some(ver), _) => format!("({ver})"),
                (true, true, _, Some(local)) => format!("({local} ➡️  {})", online_ver.unwrap()),
                (true, false, _, Some(local)) => format!("(✅ {local})"),
                _ => format!("({})", target_ver),
            },
            FmtPrintCaller::Install(_) => format!("({target_ver})"),
            FmtPrintCaller::Update(_) => {
                format!(
                    "({} ➡️  {target_ver})",
                    local_ver.unwrap_or(&"0.0.0.0".to_string())
                )
            }
            FmtPrintCaller::Uninstall => {
                format!("({})", local_ver.unwrap_or(&"0.0.0.0".to_string()))
            }
        };

        // 标题
        let title = format!(
            "{}/{} {}\n",
            self.scope.italic(),
            self.name.bold(),
            version_tip
        );

        // 来源行
        let source_tip = match fmt_caller {
            FmtPrintCaller::Install(matcher) => format!(
                "{}{}\n",
                "Source: ".truecolor(100, 100, 100),
                matcher.to_string().truecolor(100, 100, 100)
            ),
            FmtPrintCaller::Update(matcher) => format!(
                "{}{}\n",
                "Source: ".truecolor(100, 100, 100),
                matcher.to_string().truecolor(100, 100, 100)
            ),
            _ => "".to_string(),
        };

        Ok((title, source_tip))
    }
}

impl FmtPrint for Info {
    fn fmt_print(&self, fmt_caller: FmtPrintCaller, show_emojis: bool) -> Result<String> {
        let mut output = String::new();

        let (title, source) = self.get_common_tips(&fmt_caller)?;

        // 标题行
        output.push_str(&title);

        // 来源行
        output.push_str(&source);

        // 分割线
        output.push_str(&"-".repeat(71));
        output.push('\n');
        if let Some(meta) = &self.meta {
            let package = &meta.package.package;
            // Basic 部分
            output.push_str(&format!("{}\n", "Basic".bold()));
            output.push_str(&format!(
                "·{} Description: {}\n",
                if show_emojis {
                    format!(" {}", "📝")
                } else {
                    "".to_string()
                },
                package.description
            ));
            output.push_str(&format!(
                "·{} Author:      {}\n",
                if show_emojis {
                    format!(" {}", "👤")
                } else {
                    "".to_string()
                },
                package.authors.join(", ")
            ));
            if let Some(license) = &package.license {
                output.push_str(&format!(
                    "·{} License:     {}\n",
                    if show_emojis {
                        format!(" {}", "📜")
                    } else {
                        "".to_string()
                    },
                    license
                ));
            }
            output.push('\n');

            // Software 部分
            if let Some(software) = &meta.package.software {
                output.push_str(&format!("{}\n", "Software".bold()));
                output.push_str(&format!(
                    "·{} Upstream:    {}\n",
                    if show_emojis {
                        format!(" {}", "🔗")
                    } else {
                        "".to_string()
                    },
                    software.upstream
                ));
                output.push_str(&format!(
                    "·{} Category:    {}\n",
                    if show_emojis {
                        format!(" {}", "📂")
                    } else {
                        "".to_string()
                    },
                    software.category
                ));
                if let Some(arch) = &software.arch {
                    output.push_str(&format!(
                        "·{} Arch:        {}\n",
                        if show_emojis {
                            format!(" {}", "🖥️")
                        } else {
                            "".to_string()
                        },
                        arch
                    ));
                }
                output.push_str(&format!(
                    "·{} Language:    {}\n",
                    if show_emojis {
                        format!(" {}", "🌐")
                    } else {
                        "".to_string()
                    },
                    software.language
                ));
                if let Some(alias) = &software.alias {
                    output.push_str(&format!(
                        "·{} Alias:       {}\n",
                        if show_emojis {
                            format!(" {}", "🌟")
                        } else {
                            "".to_string()
                        },
                        alias
                    ));
                }
                if let Some(tags) = &software.tags {
                    if !tags.is_empty() {
                        output.push_str(&format!(
                            "·{} Tags:        {}\n",
                            if show_emojis {
                                format!(" {}", "🏷️")
                            } else {
                                "".to_string()
                            },
                            tags.join(", ")
                        ));
                    }
                }
                output.push('\n');

                // Meta 部分（权限）
                output.push_str(&format!("{}\n", "Meta".bold()));
                output.push_str(&format!(
                    "·{} Permissions: \n",
                    if show_emojis {
                        format!(" {}", "🛡️")
                    } else {
                        "".to_string()
                    },
                ));
                for perm in &meta.permissions {
                    let key: &'static str = perm.key.clone().into();
                    let level: &'static str = perm.level.clone().into();
                    output.push_str(&format!(
                        "    ·{} Key:     {}\n",
                        if show_emojis {
                            format!(" {}", "👀")
                        } else {
                            "".to_string()
                        },
                        key
                    ));
                    output.push_str(&format!(
                        "    ·{} Level:   {}\n",
                        if show_emojis {
                            match perm.level {
                                PermissionLevel::Sensitive => " 🔴",
                                PermissionLevel::Important => " 🟡",
                                PermissionLevel::Normal => " 🔵",
                            }
                        } else {
                            ""
                        },
                        level
                    ));
                    output.push_str(&format!(
                        "    ·{} Targets: \n",
                        if show_emojis {
                            format!(" {}", "🎯")
                        } else {
                            "".to_string()
                        },
                    ));
                    for target in &perm.targets {
                        output.push_str(&format!("      · {}\n", target));
                    }
                }
            }
        }

        output.push_str(&"-".repeat(71));
        output.push('\n');

        Ok(output)
    }
    fn fmt_brief_print(&self, fmt_caller: FmtPrintCaller) -> Result<String> {
        let mut output = String::new();
        let (title, source) = self.get_common_tips(&fmt_caller)?;
        output.push_str(&format!("· {title}"));
        if !source.is_empty() {
            output.push_str(&format!("  {source}"));
        }

        // 收集权限简报
        let need_permission = matches!(
            fmt_caller,
            FmtPrintCaller::Install(_) | FmtPrintCaller::Update(_)
        );
        if need_permission {
            let mut sensitive_count = 0;
            let mut important_count = 0;
            for perm in &self.meta.as_ref().unwrap().permissions {
                match perm.level {
                    PermissionLevel::Sensitive => sensitive_count += 1,
                    PermissionLevel::Important => important_count += 1,
                    _ => {}
                }
            }
            if sensitive_count + important_count > 0 {
                let mut perm = format!("{}", "Permission:".truecolor(100, 100, 100));
                if sensitive_count > 0 {
                    perm.push_str(&format!(
                        " {} {}",
                        sensitive_count.to_string().red(),
                        "Sensitive".red()
                    ));
                }
                if important_count > 0 {
                    perm.push_str(&format!(
                        " {} {}",
                        important_count.to_string().yellow(),
                        "Important".yellow()
                    ));
                }

                output.push_str(&format!("  {}\n", perm));
            }
        }

        Ok(output)
    }
}

#[test]
fn test_info() {
    use crate::types::constants::{WORKFLOW_REMOVE, WORKFLOW_SETUP};
    use crate::types::package::GlobalPackage;
    use crate::types::permissions::Permission;
    let demo_pkg = GlobalPackage::_demo();
    let info = Info {
        name: "VSCode".to_string(),
        scope: "Microsoft".to_string(),
        target: InfoDiff {
            version: "1.77.3".to_string(),
            authors: vec!["Microsoft".to_string()],
        },
        local: Some(InfoDiff {
            version: "1.77.3".to_string(),
            authors: vec!["Microsoft".to_string()],
        }),
        online: Some(InfoDiff {
            version: "1.77.4".to_string(),
            authors: vec!["Microsoft".to_string()],
        }),
        // package: Some(demo_pkg.package.clone()),
        // software: demo_pkg.software.clone(),
        meta: Some(MetaResult {
            temp_dir: None,
            permissions: vec![
                Permission {
                    key: super::permissions::PermissionKey::execute_custom,
                    level: PermissionLevel::Sensitive,
                    targets: vec!["cmd.exe".to_string()],
                },
                Permission {
                    key: super::permissions::PermissionKey::execute_installer,
                    level: PermissionLevel::Important,
                    targets: vec!["installer.exe".to_string()],
                },
                Permission {
                    key: super::permissions::PermissionKey::link_desktop,
                    level: PermissionLevel::Normal,
                    targets: vec!["Install".to_string()],
                },
            ],
            workflows: vec![WORKFLOW_SETUP.to_string(), WORKFLOW_REMOVE.to_string()],
            package: demo_pkg,
        }),
    };
    use crate::utils::fmt_print::PackageSource;

    let install = info
        .fmt_print(
            FmtPrintCaller::Install(PackageSource::Mirror("Official".to_string())),
            true,
        )
        .unwrap();
    assert!(install.contains("Mirror 'Official'"));
    assert!(install.contains("📝 Description"));
    assert!(install.contains("🛡️ Permissions"));
    assert!(install.contains("cmd.exe"));

    let mut update_info = info.clone();
    update_info.target = update_info.online.clone().unwrap();
    let update = update_info
        .fmt_brief_print(FmtPrintCaller::Update(PackageSource::Url(
            "https://example.test/vscode.nep".to_string(),
        )))
        .unwrap();
    assert!(update.contains("https://example.test/vscode.nep"));
    assert!(update.contains("1.77.3 ➡️  1.77.4"));
    assert!(update.contains("Sensitive"));
    assert!(update.contains("Important"));

    let plain = info.fmt_print(FmtPrintCaller::Info, false).unwrap();
    assert!(plain.contains("1.77.3 ➡️  1.77.4"));
    assert!(plain.contains("Description"));
    assert!(plain.contains("cmd.exe"));
    assert!(!plain.contains("📝"));
    assert!(!plain.contains("🛡️"));
}

#[test]
fn test_info_diff_default() {
    let diff = InfoDiff::default();
    assert_eq!(diff.version, "0.0.0.0");
    assert!(diff.authors.is_empty());
}

#[test]
fn test_update_info_display() {
    let info = UpdateInfo {
        name: "VSCode".to_string(),
        scope: "Microsoft".to_string(),
        from_version: "1.0.0".to_string(),
        to_version: "1.1.0".to_string(),
    };
    let output = info.to_string();
    assert!(output.contains("Microsoft"));
    assert!(output.contains("VSCode"));
    assert!(output.contains("1.0.0"));
    assert!(output.contains("1.1.0"));
}

#[test]
fn test_update_info_format_success() {
    let info = UpdateInfo {
        name: "VSCode".to_string(),
        scope: "Microsoft".to_string(),
        from_version: "1.0.0".to_string(),
        to_version: "1.1.0".to_string(),
    };
    let output = info.format_success();
    assert!(output.contains("updated successfully"));
    assert!(output.contains("1.0.0"));
    assert!(output.contains("1.1.0"));
}

#[test]
fn test_info_version_tips_follow_local_and_online_state() {
    let mut info = Info {
        name: "VSCode".to_string(),
        scope: "Microsoft".to_string(),
        target: InfoDiff {
            version: "1.8.0".to_string(),
            authors: vec![],
        },
        local: None,
        online: None,
        meta: None,
    };

    let (title, source) = info.get_common_tips(&FmtPrintCaller::Info).unwrap();
    assert!(title.ends_with("(1.8.0)\n"));
    assert!(source.is_empty());

    info.online = Some(InfoDiff {
        version: "1.9.0".to_string(),
        authors: vec![],
    });
    let (title, _) = info.get_common_tips(&FmtPrintCaller::Info).unwrap();
    assert!(title.ends_with("(1.9.0)\n"));

    info.local = info.online.clone();
    let (title, _) = info.get_common_tips(&FmtPrintCaller::Info).unwrap();
    assert!(title.ends_with("(✅ 1.9.0)\n"));
    let (title, _) = info.get_common_tips(&FmtPrintCaller::Uninstall).unwrap();
    assert!(title.ends_with("(1.9.0)\n"));

    info.online.as_mut().unwrap().version = "broken".to_string();
    assert!(info.get_common_tips(&FmtPrintCaller::Info).is_err());
}
