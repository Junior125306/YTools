//! 搜索模块
//!
//! 在配置的搜索目录下查找文件夹、文件和快捷方式，支持拼音与模糊匹配。

use pinyin::ToPinyinMulti;
use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_PINYIN_VARIANTS: usize = 32;
const MAX_READINGS_PER_CHAR: usize = 2;

/// 单个搜索目录最多读取的直接子项，避免超大目录把输入卡死
const MAX_SCANNED: usize = 8000;
/// 有关键字时返回的结果上限
const MAX_RESULTS: usize = 80;
/// 没有直接命中时，模糊打分的候选上限
const MAX_FUZZY_CANDIDATES: usize = 800;

/// 工作区搜索命中
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct WorkspaceHit {
    pub name: String,
    pub path: String,
    /// dir：目录；file：普通文件；shortcut：快捷方式（.lnk / .url）
    pub kind: String,
}

fn expand_pinyin_variants(current: &[String], additions: &[String]) -> Vec<String> {
    let mut next = Vec::new();
    for addition in additions {
        for base in current {
            if next.len() >= MAX_PINYIN_VARIANTS {
                return next;
            }
            let mut combined = base.clone();
            combined.push_str(addition);
            next.push(combined);
        }
    }
    next
}

/// 规范化字符串：转小写并移除常见分隔符，便于宽松匹配
pub(crate) fn normalize(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// 将中文字符串转换为拼音全拼（小写，无分隔符）
/// 为了处理多音字，返回多个可能的拼音组合
fn to_pinyin_full_multi(text: &str) -> Vec<String> {
    let mut current_results = vec![String::new()];

    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            // ASCII 字母保留（转小写）
            let lower = c.to_lowercase().to_string();
            for result in current_results.iter_mut() {
                result.push_str(&lower);
            }
        } else if c.is_ascii() {
            // 其他 ASCII 字符保留
            for result in current_results.iter_mut() {
                result.push(c);
            }
        } else {
            // 中文字符：获取所有可能的拼音（使用 ToPinyinMulti）
            if let Some(pinyin_multi) = c.to_pinyin_multi() {
                let additions: Vec<String> = pinyin_multi
                    .into_iter()
                    .take(MAX_READINGS_PER_CHAR)
                    .map(|p| p.plain().to_string())
                    .collect();
                let new_results = expand_pinyin_variants(&current_results, &additions);
                if !new_results.is_empty() {
                    current_results = new_results;
                }
            }
        }
    }

    current_results
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect()
}

/// 将中文字符串转换为拼音首字母缩写（小写）
/// 为了处理多音字，返回多个可能的首字母组合
fn to_pinyin_initials_multi(text: &str) -> Vec<String> {
    let mut current_results = vec![String::new()];

    for c in text.chars() {
        if c.is_ascii_alphabetic() {
            // ASCII 字母保留（转小写）
            let lower = c.to_lowercase().to_string();
            for result in current_results.iter_mut() {
                result.push_str(&lower);
            }
        } else if c.is_ascii() {
            // 跳过其他 ASCII 字符
            continue;
        } else {
            // 中文字符：获取所有可能的拼音首字母（使用 ToPinyinMulti）
            if let Some(pinyin_multi) = c.to_pinyin_multi() {
                let additions: Vec<String> = pinyin_multi
                    .into_iter()
                    .take(MAX_READINGS_PER_CHAR)
                    .filter_map(|p| p.plain().chars().next().map(|ch| ch.to_string()))
                    .collect();
                let new_results = expand_pinyin_variants(&current_results, &additions);
                if !new_results.is_empty() {
                    current_results = new_results;
                }
            }
        }
    }

    current_results
        .into_iter()
        .map(|s| s.to_lowercase())
        .collect()
}

/// 最长公共子串长度（连续匹配长度）
fn longest_common_substring_len(a: &str, b: &str) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let mut dp = vec![0usize; bc.len() + 1];
    let mut best = 0usize;
    for i in 1..=ac.len() {
        let mut prev = 0usize;
        for j in 1..=bc.len() {
            let tmp = dp[j];
            if ac[i - 1] == bc[j - 1] {
                dp[j] = prev + 1;
                if dp[j] > best {
                    best = dp[j];
                }
            } else {
                dp[j] = 0;
            }
            prev = tmp;
        }
    }
    best
}

/// 最长公共子序列长度（非连续匹配总量）
fn longest_common_subsequence_len(a: &str, b: &str) -> usize {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let mut prev = vec![0usize; bc.len() + 1];
    let mut curr = vec![0usize; bc.len() + 1];
    for i in 1..=ac.len() {
        for j in 1..=bc.len() {
            curr[j] = if ac[i - 1] == bc[j - 1] {
                prev[j - 1] + 1
            } else {
                prev[j].max(curr[j - 1])
            };
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bc.len()]
}

/// Levenshtein 编辑距离（大小写与分隔符已通过 normalize 处理在外部）
fn levenshtein_distance(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let n = ac.len();
    let m = bc.len();
    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut prev: Vec<usize> = (0..=m).collect();
    let mut curr: Vec<usize> = vec![0; m + 1];
    for i in 1..=n {
        curr[0] = i;
        for j in 1..=m {
            let cost = if ac[i - 1] == bc[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1) // 删除
                .min(curr[j - 1] + 1) // 插入
                .min(prev[j - 1] + cost); // 替换
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[m]
}

fn is_safe_search_root(path: &Path) -> bool {
    !path.components().any(|c| matches!(c, Component::ParentDir))
}

fn entry_kind(name: &str, is_dir: bool) -> &'static str {
    if is_dir {
        return "dir";
    }
    let lower = name.to_lowercase();
    if lower.ends_with(".lnk") || lower.ends_with(".url") {
        "shortcut"
    } else {
        "file"
    }
}

/// 只收集搜索目录的直接子项：文件夹、文件和快捷方式，不进入子目录。
fn collect_entries(root: &Path) -> Vec<WorkspaceHit> {
    let mut hits = Vec::new();
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(_) => return hits,
    };
    for entry in entries.flatten() {
        if hits.len() >= MAX_SCANNED {
            break;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        if file_type.is_dir() {
            hits.push(WorkspaceHit {
                name,
                path: path.to_string_lossy().to_string(),
                kind: "dir".to_string(),
            });
        } else if file_type.is_file() {
            hits.push(WorkspaceHit {
                kind: entry_kind(&name, false).to_string(),
                name,
                path: path.to_string_lossy().to_string(),
            });
        }
    }
    hits
}

fn name_matches(name: &str, query_lower: &str, query_norm: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    let name_lower = name.to_lowercase();
    if name_lower.contains(query_lower) {
        return true;
    }
    if !query_norm.is_empty() && normalize(&name_lower).contains(query_norm) {
        return true;
    }
    // 拼音只用于「用字母搜中文名」，纯英文文件名的字面匹配已经覆盖
    if query_lower.chars().all(|c| c.is_ascii()) && name.chars().any(|c| !c.is_ascii()) {
        if to_pinyin_full_multi(name)
            .iter()
            .any(|py| py.contains(query_lower))
        {
            return true;
        }
        if to_pinyin_initials_multi(name)
            .iter()
            .any(|py| py.contains(query_lower))
        {
            return true;
        }
    }
    false
}

fn match_rank(name: &str, query_lower: &str) -> u8 {
    if query_lower.is_empty() {
        return 1;
    }
    let name_lower = name.to_lowercase();
    let stem = name_lower
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name_lower.as_str());
    if name_lower == query_lower || stem == query_lower {
        0
    } else if name_lower.starts_with(query_lower) || stem.starts_with(query_lower) {
        1
    } else {
        2
    }
}

fn fuzzy_score(name: &str, query_norm: &str, query_lower: &str) -> (usize, usize, usize) {
    let name_norm = normalize(&name.to_lowercase());
    let mut best_lcs_sub = longest_common_substring_len(&name_norm, query_norm);
    let mut best_lcs_seq = longest_common_subsequence_len(&name_norm, query_norm);
    let mut best_edit = levenshtein_distance(&name_norm, query_norm);

    if query_lower.chars().all(|c| c.is_ascii()) && name.chars().any(|c| !c.is_ascii()) {
        for pinyin in to_pinyin_full_multi(name) {
            best_lcs_sub = best_lcs_sub.max(longest_common_substring_len(&pinyin, query_lower));
            best_lcs_seq = best_lcs_seq.max(longest_common_subsequence_len(&pinyin, query_lower));
            best_edit = best_edit.min(levenshtein_distance(&pinyin, query_lower));
        }
        for initials in to_pinyin_initials_multi(name) {
            best_lcs_sub = best_lcs_sub.max(longest_common_substring_len(&initials, query_lower));
            best_lcs_seq = best_lcs_seq.max(longest_common_subsequence_len(&initials, query_lower));
            best_edit = best_edit.min(levenshtein_distance(&initials, query_lower));
        }
    }

    (best_lcs_sub, best_lcs_seq, best_edit)
}

/// 搜索工作区中的文件夹、文件和快捷方式
#[tauri::command]
pub fn search_workspaces(
    query: String,
    directories: Vec<String>,
) -> Result<Vec<WorkspaceHit>, String> {
    if directories.is_empty() {
        return Ok(Vec::new());
    }

    let query_lower = query.to_lowercase();
    let query_norm = normalize(&query_lower);
    let query_empty = query.is_empty();
    let mut matched: Vec<WorkspaceHit> = Vec::new();
    let mut all_hits: Vec<WorkspaceHit> = Vec::new();

    for workspace_dir_str in directories {
        let workspace_dir = PathBuf::from(&workspace_dir_str);
        if !is_safe_search_root(&workspace_dir) || !workspace_dir.is_dir() {
            continue;
        }
        for hit in collect_entries(&workspace_dir) {
            let is_match = query_empty || name_matches(&hit.name, &query_lower, &query_norm);
            if is_match {
                matched.push(hit.clone());
            }
            all_hits.push(hit);
        }
    }

    if !matched.is_empty() || query_empty {
        matched.sort_by(|a, b| {
            match_rank(&a.name, &query_lower)
                .cmp(&match_rank(&b.name, &query_lower))
                .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then(a.path.cmp(&b.path))
        });
        if !query_empty && matched.len() > MAX_RESULTS {
            matched.truncate(MAX_RESULTS);
        }
        return Ok(matched);
    }

    if all_hits.len() > MAX_FUZZY_CANDIDATES {
        return Ok(Vec::new());
    }

    let mut scored: Vec<(WorkspaceHit, usize, usize, usize)> = Vec::new();
    for hit in all_hits {
        let (lcs_sub, lcs_seq, edit) = fuzzy_score(&hit.name, &query_norm, &query_lower);
        scored.push((hit, lcs_sub, lcs_seq, edit));
    }

    scored.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.2.cmp(&a.2))
            .then(a.3.cmp(&b.3))
            .then(a.0.name.cmp(&b.0.name))
    });

    Ok(scored.into_iter().take(5).map(|t| t.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_normalize() {
        assert_eq!(normalize("Hello-World"), "helloworld");
        assert_eq!(normalize("Test_123"), "test123");
        assert_eq!(normalize("项目-管理"), "项目管理");
        assert_eq!(normalize(""), "");
    }

    #[test]
    fn test_search_workspaces_empty_directories() {
        // 测试空目录列表
        let result = search_workspaces("test".to_string(), vec![]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Vec::<WorkspaceHit>::new());
    }

    #[test]
    fn test_search_workspaces_empty_query() {
        // 创建临时目录结构
        let temp_dir = TempDir::new().unwrap();
        let workspace_dir = temp_dir.path();

        // 创建测试目录
        fs::create_dir_all(workspace_dir.join("dir1")).unwrap();
        fs::create_dir_all(workspace_dir.join("dir2")).unwrap();
        fs::create_dir_all(workspace_dir.join("dir3")).unwrap();

        // 测试空查询应该返回所有目录
        let result = search_workspaces(
            "".to_string(),
            vec![workspace_dir.to_string_lossy().to_string()],
        );
        assert!(result.is_ok());
        let results = result.unwrap();
        assert!(results.iter().any(|h| h.name == "dir1"));
        assert!(results.iter().any(|h| h.name == "dir2"));
        assert!(results.iter().any(|h| h.name == "dir3"));
    }

    #[test]
    fn test_search_workspaces_exact_match() {
        // 创建临时目录结构
        let temp_dir = TempDir::new().unwrap();
        let workspace_dir = temp_dir.path();

        fs::create_dir_all(workspace_dir.join("my-project")).unwrap();
        fs::create_dir_all(workspace_dir.join("other-project")).unwrap();

        // 测试精确匹配
        let result = search_workspaces(
            "my-project".to_string(),
            vec![workspace_dir.to_string_lossy().to_string()],
        );
        assert!(result.is_ok());
        let results = result.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].name, "my-project");
        assert!(results[0].path.ends_with("my-project"));
    }

    #[test]
    fn test_search_workspaces_partial_match() {
        // 创建临时目录结构
        let temp_dir = TempDir::new().unwrap();
        let workspace_dir = temp_dir.path();

        fs::create_dir_all(workspace_dir.join("my-project-v2")).unwrap();
        fs::create_dir_all(workspace_dir.join("other-project")).unwrap();

        // 测试部分匹配
        let result = search_workspaces(
            "my-project".to_string(),
            vec![workspace_dir.to_string_lossy().to_string()],
        );
        assert!(result.is_ok());
        let results = result.unwrap();
        assert!(results.iter().any(|h| h.name == "my-project-v2"));
    }

    #[test]
    fn test_search_workspaces_case_insensitive() {
        // 创建临时目录结构
        let temp_dir = TempDir::new().unwrap();
        let workspace_dir = temp_dir.path();

        fs::create_dir_all(workspace_dir.join("MyProject")).unwrap();

        // 测试大小写不敏感
        let result = search_workspaces(
            "myproject".to_string(),
            vec![workspace_dir.to_string_lossy().to_string()],
        );
        assert!(result.is_ok());
        let results = result.unwrap();
        assert!(results.iter().any(|h| h.name == "MyProject"));
    }

    #[test]
    fn test_search_workspaces_nonexistent_directory() {
        // 测试不存在的目录应该被跳过
        let result = search_workspaces("test".to_string(), vec!["/nonexistent/path".to_string()]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), Vec::<WorkspaceHit>::new());
    }

    #[test]
    fn test_search_only_direct_children() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();
        fs::write(root.join("readme-note.txt"), "hi").unwrap();
        fs::write(root.join("launch-me.lnk"), "").unwrap();
        let project = root.join("alpha-app");
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(project.join("src").join("inner-note.txt"), "x").unwrap();
        fs::write(project.join("nested-link.lnk"), "").unwrap();

        let files = search_workspaces(
            "readme-note".to_string(),
            vec![root.to_string_lossy().to_string()],
        )
        .unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].kind, "file");
        assert!(files[0].path.ends_with("readme-note.txt"));

        let shortcuts = search_workspaces(
            "launch-me".to_string(),
            vec![root.to_string_lossy().to_string()],
        )
        .unwrap();
        assert_eq!(shortcuts.len(), 1);
        assert_eq!(shortcuts[0].kind, "shortcut");

        let nested = search_workspaces(
            "inner-note".to_string(),
            vec![root.to_string_lossy().to_string()],
        )
        .unwrap();
        assert!(nested.iter().all(|hit| hit.name != "inner-note.txt"));

        let nested_link = search_workspaces(
            "nested-link".to_string(),
            vec![root.to_string_lossy().to_string()],
        )
        .unwrap();
        assert!(nested_link.iter().all(|hit| hit.name != "nested-link.lnk"));
    }

    #[test]
    fn test_empty_query_includes_top_level_file_not_nested() {
        let temp_dir = TempDir::new().unwrap();
        let root = temp_dir.path();
        fs::write(root.join("top.txt"), "a").unwrap();
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub").join("nested.txt"), "b").unwrap();

        let results =
            search_workspaces("".to_string(), vec![root.to_string_lossy().to_string()]).unwrap();
        assert!(results
            .iter()
            .any(|hit| hit.name == "top.txt" && hit.kind == "file"));
        assert!(results
            .iter()
            .any(|hit| hit.name == "sub" && hit.kind == "dir"));
        assert!(results.iter().all(|hit| hit.name != "nested.txt"));
    }
}
