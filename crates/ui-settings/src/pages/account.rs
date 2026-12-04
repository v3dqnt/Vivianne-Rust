//! Account: the person's own picture and name. What has been used and spent is on the Usage page.

use gpui_kit::component::IconName;
use gpui_kit::component::setting::{SettingGroup, SettingPage};

use crate::values::Shared;

pub fn page(values: &Shared) -> SettingPage {
    SettingPage::new("Account")
        .icon(IconName::User)
        .description("You. Usage, plans and spend are on the Usage page, beside Settings in the sidebar.")
        .group(SettingGroup::new().item(super::account_profile::item(values)))
}
