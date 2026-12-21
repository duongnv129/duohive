//! The fixed list of features whose use is counted (TD §5.8, *Counters*).

use serde::{Deserialize, Serialize};

macro_rules! features {
    ($($variant:ident => $id:literal),+ $(,)?) => {
        /// One countable feature: a screen opened, a pane shown, an action used, or a card answered.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum Feature {
            $(
                #[doc = $id]
                $variant,
            )+
        }

        impl Feature {
            /// Every feature, in a stable order.
            pub const ALL: &'static [Feature] = &[$(Feature::$variant),+];

            /// The stable name stored and shown; equal to the serde name.
            pub fn id(self) -> &'static str {
                match self {
                    $(Feature::$variant => $id,)+
                }
            }
        }
    };
}

features! {
    ScreenSettings => "screen_settings",
    ScreenKeys => "screen_keys",
    ScreenHelp => "screen_help",
    ScreenOrgEditor => "screen_org_editor",
    ScreenResumePicker => "screen_resume_picker",
    ScreenNodeMenu => "screen_node_menu",
    PaneChatShown => "pane_chat_shown",
    PaneChatHidden => "pane_chat_hidden",
    ActionFilter => "action_filter",
    ActionStop => "action_stop",
    ActionRestart => "action_restart",
    ActionResume => "action_resume",
    ActionMoveAgent => "action_move_agent",
    ActionMessageAgent => "action_message_agent",
    CardApproved => "card_approved",
    CardRejected => "card_rejected",
    CardEdited => "card_edited",
    CardFromDuo => "card_from_duo",
    CardFromReview => "card_from_review",
    CardFromSystem => "card_from_system",
}
