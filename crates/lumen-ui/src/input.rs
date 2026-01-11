//! 输入处理（键盘快捷键）

use crate::{Key, KeyCode};

/// 可执行的快捷键动作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
	QuitWindow,
}

impl Action {
	pub fn from_str(s: &str) -> Option<Self> {
		match s.trim().to_ascii_lowercase().as_str() {
			"quit.window" | "quit" | "exit" => Some(Self::QuitWindow),
			_ => None,
		}
	}
}

/// 将 Key/Modifiers 规范化为配置文件中的字符串形式
/// 例：ctrl+c、ctrl+shift+x
pub fn format_keybinding(key: &Key) -> Option<String> {
	let mut parts: Vec<&'static str> = Vec::new();
	let m = key.modifiers;
	if m.ctrl {
		parts.push("ctrl");
	}
	if m.shift {
		parts.push("shift");
	}
	if m.alt {
		parts.push("alt");
	}
	if m.logo {
		parts.push("logo");
	}

	let key_part: String = match key.code {
		KeyCode::Character(ch) => ch.to_ascii_lowercase().to_string(),
		KeyCode::Enter => "enter".to_string(),
		KeyCode::Backspace => "backspace".to_string(),
		KeyCode::Tab => "tab".to_string(),
		KeyCode::Escape => "esc".to_string(),
		KeyCode::Up => "up".to_string(),
		KeyCode::Down => "down".to_string(),
		KeyCode::Left => "left".to_string(),
		KeyCode::Right => "right".to_string(),
	};

	if parts.is_empty() {
		// 目前仅把“带 modifier 的快捷键”当作 keybinding
		return None;
	}

	let mut out = String::new();
	for (i, p) in parts.iter().enumerate() {
		if i > 0 {
			out.push('+');
		}
		out.push_str(p);
	}
	out.push('+');
	out.push_str(&key_part);
	Some(out)
}

/// 将配置文件中的按键字符串规范化（去空格、小写、mod 排序）
pub fn normalize_keybinding_str(s: &str) -> String {
	let s = s.trim().to_ascii_lowercase();
	let mut parts: Vec<&str> = s.split('+').map(|p| p.trim()).filter(|p| !p.is_empty()).collect();
	if parts.len() <= 1 {
		return s;
	}

	// 最后一段视为 key，其余为 modifiers
	let key = parts.pop().unwrap();
	parts.sort();
	let mut out = parts.join("+");
	out.push('+');
	out.push_str(key);
	out
}

/// 匹配一条键盘事件是否触发动作
pub fn match_action(
	key: &Key,
	bindings: &std::collections::BTreeMap<String, String>,
) -> Option<Action> {
	let formatted = format_keybinding(key)?;
	let needle = normalize_keybinding_str(&formatted);
	let action = bindings.get(&needle).or_else(|| bindings.get(&formatted))?;
	Action::from_str(action)
}

