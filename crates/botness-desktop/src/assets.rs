//! アイコンの SVG。gpui-component の IconName が使う分（gpui-component-assets）に、
//! 足りない Lucide のアイコン（assets/icons/、ISC ライセンス、LICENSE-lucide）を足して 1 つの AssetSource にする。

use gpui::{AssetSource, Result, SharedString};
use gpui_component::IconNamed;
use std::borrow::Cow;

macro_rules! own_icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        /// IconName に無い Lucide のアイコン
        #[derive(Clone, Copy)]
        pub enum Ico { $($name),* }
        impl IconNamed for Ico {
            fn path(self) -> SharedString {
                match self { $(Ico::$name => concat!("icons/", $file).into()),* }
            }
        }
        const OWN: &[(&str, &[u8])] = &[$((concat!("icons/", $file), include_bytes!(concat!("../assets/icons/", $file)))),*];
    };
}

own_icons! {
    GitBranch = "git-branch.svg",
    GitCommit = "git-commit-horizontal.svg",
    FileDiff = "file-diff.svg",
    Refresh = "refresh-cw.svg",
    Power = "power.svg",
    Play = "play.svg",
    Stop = "circle-stop.svg",
    Hand = "hand.svg",
    Package = "package.svg",
    Brain = "brain.svg",
    FilePen = "file-pen-line.svg",
    FileText = "file-text.svg",
    Wrench = "wrench.svg",
    AtSign = "at-sign.svg",
    Paperclip = "paperclip.svg",
    Code = "code-xml.svg",
    FolderOpen = "folder-open.svg",
    Columns2 = "columns-2.svg",
    Rows2 = "rows-2.svg",
    GripVertical = "grip-vertical.svg",
    Trash = "trash-2.svg",
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match OWN.iter().find(|(p, _)| *p == path) {
            Some((_, b)) => Ok(Some(Cow::Borrowed(b))),
            None => gpui_component_assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut v = gpui_component_assets::Assets.list(path)?;
        v.extend(OWN.iter().filter(|(p, _)| p.starts_with(path)).map(|(p, _)| SharedString::from(*p)));
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_and_bundled_icons_load() {
        for (p, _) in OWN {
            assert!(Assets.load(p).unwrap().is_some_and(|b| std::str::from_utf8(&b).unwrap().contains("<svg")), "{p}");
        }
        assert!(Assets.load("icons/folder.svg").unwrap().is_some());
    }
}
