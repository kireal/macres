//! The guide supplies the voice and appearance. It never interprets samples,
//! chooses a different leader, or changes which measurements are available.
use super::Skin;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Persona {
    Byte,
    Vega,
    Riff,
    Mica,
    Dash,
}

impl Skin {
    pub const fn guide(self) -> Persona {
        match self {
            Self::Night => Persona::Byte,
            Self::Expanse => Persona::Vega,
            Self::Winamp => Persona::Riff,
            Self::MacOS => Persona::Mica,
            Self::Terminal => Persona::Dash,
        }
    }
}

impl Persona {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Byte => "Byte",
            Self::Vega => "Vega",
            Self::Riff => "Riff",
            Self::Mica => "Mica",
            Self::Dash => "Dash",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Byte => "BYTE",
            Self::Vega => "VEGA",
            Self::Riff => "RIFF",
            Self::Mica => "Mica",
            Self::Dash => "DASH",
        }
    }

    pub const fn role(self) -> &'static str {
        match self {
            Self::Byte => "Activity guide",
            Self::Vega => "Flight navigator",
            Self::Riff => "Studio DJ",
            Self::Mica => "Desk companion",
            Self::Dash => "Shell guide",
        }
    }

    pub const fn recap(self) -> &'static str {
        match self {
            Self::Byte => "Recap",
            Self::Vega => "Briefing",
            Self::Riff => "Replay",
            Self::Mica => "Summary",
            Self::Dash => "Status",
        }
    }

    pub const fn hello(self) -> &'static str {
        match self {
            Self::Byte => {
                "Hi, I’m Byte! I’m checking load, traffic and power. Tap a reading to ask me about it."
            }
            Self::Vega => {
                "Vega here. I’m your flight navigator. Select a reading and I’ll brief you on what changed."
            }
            Self::Riff => {
                "Hey, I’m Riff, your studio DJ. Want to know which app topped the charts? Try “top apps”."
            }
            Self::Mica => {
                "I’m Mica. I’ll keep an eye on your Mac from my sunny spot. Pick a reading and we’ll take a closer look."
            }
            Self::Dash => {
                "Dash here, your shell guide. Try “status 15m” for a recap or “top apps” for the leaders."
            }
        }
    }

    pub const fn waiting(self) -> &'static str {
        match self {
            Self::Byte => {
                "Hi, I’m Byte! I’m taking my first readings. Ask me what’s happening in a moment."
            }
            Self::Vega => {
                "Vega on station. Waiting for the first readings before I report on this Mac."
            }
            Self::Riff => "Hey, I’m Riff. Give me a moment to get these meters moving.",
            Self::Mica => {
                "Hello, I’m Mica. I’m settling in while your Mac takes its first readings."
            }
            Self::Dash => "Dash here. Waiting for the first local samples.",
        }
    }

    pub const fn help(self) -> &'static str {
        match self {
            Self::Byte => {
                "Try “Which apps are growing?”, “CPU bursts”, “Who was writing?” or “Container RAM”. I use local readings only."
            }
            Self::Vega => {
                "Pick a system to inspect. Try “CPU bursts”, “GPU peak” or “network 30m”. I use local readings only."
            }
            Self::Riff => {
                "Want the highlights? Try “top apps”, “CPU bursts” or “GPU peak”. I use local readings only."
            }
            Self::Mica => {
                "Let’s start small. Try “RAM”, “Which apps are growing?” or “CPU 15m”. I use local readings only."
            }
            Self::Dash => {
                "Try “status 15m”, “CPU peak” or “top apps”. I read local counters and never run shell commands."
            }
        }
    }

    pub const fn unknown(self) -> &'static str {
        match self {
            Self::Byte => {
                "I only know this Mac’s counters. Try CPU, GPU, RAM, traffic, disk, energy or a recap."
            }
            Self::Vega => {
                "No matching instrument. Ask me about CPU, GPU, RAM, traffic, disk or energy."
            }
            Self::Riff => {
                "I missed that one. Try “top apps” or give me a meter name, like CPU or RAM."
            }
            Self::Mica => {
                "I couldn’t match that to a reading. Would a recap help? You can also ask about CPU or memory."
            }
            Self::Dash => "No matching counter. Try “status”, “CPU”, “RAM”, “disk” or “network”.",
        }
    }

    // A name on its own can be an app or a process. Only treat it as a
    // salutation with a greeting or an explicit separator.
    pub(super) fn addressed(self, text: &str) -> &str {
        let text = text.trim();
        if let Some((name, rest)) = text.split_once([',', ':'])
            && name.trim().eq_ignore_ascii_case(self.name())
            && !rest.trim().is_empty()
        {
            rest.trim()
        } else {
            text
        }
    }

    pub(super) fn is_greeting(self, text: &str) -> bool {
        let line = text
            .trim()
            .trim_end_matches(['!', '.', '?'])
            .to_ascii_lowercase();
        if matches!(
            line.as_str(),
            "hi" | "hello" | "hey" | "who are you" | "what's your name" | "what’s your name"
        ) {
            return true;
        }
        line.split_once(' ').is_some_and(|(hello, name)| {
            matches!(hello.trim_end_matches(','), "hi" | "hello" | "hey")
                && name.trim().eq_ignore_ascii_case(self.name())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn introductions_and_named_questions_use_the_current_guide() {
        let ctx = Context::default();
        let mut byte = Byte::new(&ctx, true, 900);
        for guide in Skin::ALL.map(Skin::guide) {
            byte.set_guide(guide);
            let name = guide.name();
            assert!(byte.speech.text.contains(name));
            for question in ["Who are you?".to_string(), format!("Hello, {name}!")] {
                byte.draft = question;
                byte.ask();
                assert!(byte.talk == Conversation::Greeting);
                assert_eq!(byte.speech.text, guide.hello());
            }
            byte.draft = format!("{name}, CPU peak");
            byte.ask();
            assert!(byte.talk == Conversation::Question(Ask::Resource(Topic::Cpu)));
            assert!(byte.draft.is_empty());
            assert_eq!(guide.addressed(name), name);
            byte.draft = format!("{name}, {}", guide.recap());
            byte.ask();
            assert!(byte.talk == Conversation::Question(Ask::Recap));
            assert_eq!(
                swarm::Question::parse(guide.recap()),
                swarm::Question::Recap
            );
        }
    }

    #[test]
    fn dash_accepts_status_without_swallowing_the_shell_process_name() {
        let guide = Skin::Terminal.guide();
        assert_eq!(guide, Persona::Dash);
        assert_eq!(guide.addressed("CPU for dash"), "CPU for dash");
        assert_eq!(guide.addressed("dash"), "dash");
        assert_eq!(
            voice::parse(guide.addressed("DASH: status 15m")),
            (Ask::Recap, Some(900))
        );
    }

    #[test]
    fn a_theme_change_keeps_the_draft_topic_and_window() {
        let ctx = Context::default();
        let mut byte = Byte::new(&ctx, true, 1800);
        byte.draft = "help".into();
        byte.ask();
        byte.draft = "CPU for worker.exe".into();
        for guide in Skin::ALL.map(Skin::guide) {
            byte.set_guide(guide);
            assert!(byte.talk == Conversation::Question(Ask::Help));
            assert_eq!(byte.speech.text, guide.help());
            assert_eq!(byte.window, 1800);
            assert_eq!(byte.draft, "CPU for worker.exe");
        }
    }
}
