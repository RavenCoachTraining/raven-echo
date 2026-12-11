use crate::session_state::{EchoToken, FillerToken, VolatileSessionBuffer};
use zeroize::Zeroize;

const MAX_CLOUD_TOKENS: usize = 24;
const THEME_PROMOTION_THRESHOLD: u32 = 2;

const STOP_WORDS: &[&str] = &[
    "able", "about", "above", "account", "actually", "admin", "after", "afternoon", "again",
    "against", "agenda", "agree", "agreed", "ahead", "almost", "already", "alright", "also",
    "always", "amazing", "among", "amount", "another", "answer", "anybody", "anyone", "anything",
    "anyway", "anyways", "area", "around", "asked", "asking", "away", "awesome", "back",
    "basically", "because", "become", "becomes", "been", "before", "being", "below", "between",
    "beyond", "bits", "board", "boss", "both", "brainstorm", "brainstorming", "bring", "bringing",
    "brought", "budget", "business", "calendar", "call", "called", "calling", "calls", "came",
    "cannot", "cant", "case", "certainly", "check", "client", "clients", "coach", "coaching",
    "colleague", "colleagues", "come", "comes", "coming", "company", "context", "conversation",
    "conversations", "could", "couple", "course", "current", "currently", "data", "date", "days",
    "deadline", "deadlines", "deal", "definitely", "department", "detail", "details", "didnt",
    "difference", "differences", "different", "director", "discuss", "discussed", "discussion",
    "document", "does", "doesnt", "doing", "done", "dont", "down", "during", "each", "earlier",
    "early", "either", "else", "email", "emails", "employee", "employees", "ended", "enough",
    "even", "evening", "event", "ever", "every", "everybody", "everyone", "everything", "exactly",
    "example", "examples", "executive", "eyes", "face", "fact", "fascinating", "feel", "feeling",
    "feels", "felt", "figure", "file", "files", "final", "finally", "find", "finding", "fine",
    "first", "folder", "follow", "friday", "from", "full", "gave", "general", "generally", "gets",
    "getting", "give", "given", "gives", "giving", "goes", "going", "gone", "gonna", "good",
    "gotta", "great", "group", "guess", "half", "hand", "happen", "happened", "happening",
    "happens", "hard", "have", "havent", "having", "head", "hear", "heard", "hearing", "hello",
    "help", "helpful", "here", "hers", "herself", "high", "himself", "honestly", "hour", "hours",
    "however", "human", "idea", "ideas", "important", "including", "info", "information",
    "instead", "interesting", "into", "isnt", "issue", "issues", "item", "items", "itself", "job",
    "jobs", "just", "keep", "keeping", "kept", "kind", "kinda", "knew", "know", "knowing",
    "known", "knows", "large", "last", "late", "later", "lead", "leader", "leaders", "leadership",
    "least", "leave", "left", "less", "lets", "level", "levels", "like", "likely", "list",
    "listen", "literally", "little", "live", "long", "longer", "look", "looked", "looking",
    "looks", "lots", "made", "main", "major", "make", "makes", "making", "manage", "managed",
    "management", "manager", "managers", "managing", "many", "matter", "maybe", "mean", "meaning",
    "means", "meant", "meet", "meeting", "meetings", "member", "members", "mention", "mentioned",
    "mentioning", "message", "messages", "might", "mind", "minute", "minutes", "moment", "monday",
    "month", "months", "more", "morning", "most", "move", "much", "must", "myself", "name",
    "near", "need", "needed", "needing", "needs", "neither", "never", "next", "nice", "none",
    "normal", "note", "notes", "nothing", "notice", "noticed", "noticing", "number", "office",
    "often", "okay", "once", "ones", "only", "onto", "option", "options", "order", "organization",
    "other", "others", "otherwise", "ours", "ourselves", "outcome", "outside", "over", "overall",
    "page", "part", "particular", "parts", "past", "people", "percent", "perhaps", "person",
    "personal", "phone", "piece", "pieces", "place", "plan", "planning", "plans", "play",
    "please", "point", "points", "position", "possible", "present", "pretty", "probably",
    "problem", "problems", "process", "product", "program", "project", "projects", "putting",
    "quarter", "question", "questions", "quick", "quickly", "quite", "rather", "read", "ready",
    "real", "realize", "really", "reason", "reasons", "recent", "recently", "record", "regarding",
    "related", "report", "reporting", "reports", "result", "results", "review", "right", "role",
    "roles", "said", "same", "saturday", "saying", "says", "schedule", "scheduled", "second",
    "section", "seem", "seemed", "seems", "seen", "send", "sense", "sent", "separate", "series",
    "service", "session", "sessions", "several", "shall", "share", "shared", "sharing", "short",
    "should", "shouldnt", "show", "showed", "showing", "side", "simple", "simply", "since",
    "single", "situation", "slack", "small", "some", "somebody", "someone", "something",
    "sometimes", "somewhat", "somewhere", "soon", "sort", "sorta", "sound", "sounds", "speak",
    "speaking", "specific", "specifically", "spend", "spent", "staff", "stand", "standard",
    "start", "started", "starting", "state", "status", "stay", "step", "steps", "still", "stop",
    "story", "stuff", "subject", "such", "sunday", "sure", "system", "table", "take", "taken",
    "takes", "taking", "talk", "talked", "talking", "task", "tasks", "team", "teams", "tell",
    "telling", "term", "terms", "test", "testing", "than", "thank", "thanks", "that", "thats",
    "their", "theirs", "them", "themselves", "then", "there", "theres", "these", "they", "theyre",
    "thing", "things", "think", "thinking", "thinks", "third", "this", "those", "though",
    "thought", "thoughts", "through", "thursday", "time", "timeline", "times", "today",
    "together", "told", "tomorrow", "tonight", "took", "tool", "tools", "topic", "topics", "total",
    "totally", "toward", "towards", "true", "truly", "trying", "tuesday", "turn", "turned",
    "turning", "type", "types", "under", "understand", "understanding", "until", "update",
    "updates", "upon", "used", "useful", "user", "users", "using", "usually", "various",
    "version", "very", "video", "view", "wait", "waiting", "walk", "wanna", "want", "wanted",
    "wanting", "wants", "wasnt", "watch", "watching", "ways", "wednesday", "week", "weekend",
    "weeks", "well", "went", "were", "werent", "what", "whatever", "whats", "when", "whenever",
    "where", "whereas", "wherever", "whether", "which", "while", "whole", "whom", "whose", "will",
    "with", "within", "without", "wonderful", "wont", "word", "words", "work", "worked",
    "working", "workplace", "works", "world", "would", "wouldnt", "write", "writing", "wrong",
    "yeah", "year", "years", "yesterday", "your", "youre", "yours", "yourself", "yourselves",
    "zoom",
    "clears", "throat", "cough", "coughs", "coughing", "sniffs", "sniffles", "sniffling", "sneeze", "sneezes", "sneezing", "yawn", "yawns", "yawning", "groans", "grunts", "mumbles", "sighs",
];

const NON_FILLER_IDIOMS: &[&str] = &[
    "feels like",
    "feel like",
    "felt like",
    "sounds like",
    "sound like",
    "looks like",
    "look like",
    "seems like",
    "seem like",
    "would like",
    "as well",
    "well being",
    "wellbeing",
    "right now",
    "right there",
    "right here",
    "so much",
    "so many",
    "so far",
    "so long",
    "not just",
];

const FILLER_PHRASES: &[&str] = &[
    "you know what i mean",
    "does that make sense",
    "if that makes sense",
    "at the end of the day",
    "know what i mean",
    "to be honest",
    "to be fair",
    "so to speak",
    "if you will",
    "in a sense",
    "in a way",
    "let me see",
    "lets see",
    "you know",
    "kind of",
    "sort of",
    "i mean",
    "i guess",
    "you see",
    "make sense",
];

const TONE_FILLER_PHRASES: &[&str] = &["mm hmm", "uh huh"];

const TONE_FILLER_WORDS: &[&str] = &[
    "yeah", "yep", "yup", "hm", "hmm", "mhm", "mmhmm", "uhhuh",
];

const FILLER_WORDS: &[&str] = &[
    "um",
    "umm",
    "uh",
    "uhh",
    "hm",
    "hmm",
    "ah",
    "erm",
    "so",
    "yeah",
    "yep",
    "yup",
    "well",
    "like",
    "basically",
    "actually",
    "literally",
    "honestly",
    "seriously",
    "definitely",
    "absolutely",
    "frankly",
    "right",
    "alright",
    "okay",
    "ok",
    "anyway",
    "anyways",
    "just",
    "kinda",
    "sorta",
    "totally",
    "essentially",
    "obviously",
];

struct ObservationRule {
    label: &'static str,
    phrases: &'static [&'static str],
    all_words: &'static [&'static str],
    require_client_cue: bool,
}

const CLIENT_OBSERVATION_CUES: &[&str] = &[
    "you", "your", "youre", "notice", "noticed", "noticing", "saw", "seeing", "hear", "heard",
    "hearing", "that", "there", "just",
];

const OBSERVATION_RULES: &[ObservationRule] = &[
    ObservationRule {
        label: "laughing",
        phrases: &[
            "you are laughing",
            "youre laughing",
            "you laughed",
            "that laugh",
            "the laugh",
            "nervous laugh",
        ],
        all_words: &["you", "laughing"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "chuckle",
        phrases: &["you chuckled", "that chuckle", "little chuckle", "chuckling"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "smiling",
        phrases: &[
            "you are smiling",
            "youre smiling",
            "you smiled",
            "big smile",
            "that smile",
            "the smile",
            "grinning",
        ],
        all_words: &["you", "smiling"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "eyes lit up",
        phrases: &["eyes lit up", "eyes lighting up", "eyes brighten", "eyes brightened"],
        all_words: &["eyes", "lit", "up"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "eyes widened",
        phrases: &["eyes widened", "eyes got wide", "eyes went wide"],
        all_words: &["eyes", "wide"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "tearing up",
        phrases: &["tearing up", "tears in your eyes", "eyes watered", "getting emotional"],
        all_words: &["eyes", "tears"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "looked away",
        phrases: &["looked away", "looking away", "looked down", "looked up"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "frowning",
        phrases: &["brow furrowed", "furrowed your brow", "you frowned", "frowning"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "face softened",
        phrases: &["face softened", "face lit up", "expression changed", "expression shifted"],
        all_words: &["face", "softened"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "deep breath",
        phrases: &["deep breath", "big breath", "took a breath", "holding your breath"],
        all_words: &["deep", "breath"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "big sigh",
        phrases: &["big sigh", "heavy sigh", "deep sigh", "you sighed", "that sigh", "exhaled"],
        all_words: &["you", "sigh"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "shoulders dropped",
        phrases: &["shoulders dropped", "shoulders relaxed", "shoulders came down"],
        all_words: &["shoulders", "dropped"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "tensed up",
        phrases: &["shoulders tensed", "tensed up", "tightened up", "stiffened up", "clenched"],
        all_words: &["shoulders", "tense"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "leaned in",
        phrases: &["leaned in", "leaning in", "leaned forward", "leaning forward"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "leaned back",
        phrases: &["leaned back", "leaning back", "pulled back"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "posture shifted",
        phrases: &[
            "sat up straighter",
            "sat up",
            "posture shifted",
            "posture changed",
            "shifted in your seat",
        ],
        all_words: &["posture", "shifted"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "nodding",
        phrases: &["youre nodding", "you are nodding", "nodding your head"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "shaking head",
        phrases: &["shaking your head", "shook your head"],
        all_words: &["shaking", "head"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "voice cracked",
        phrases: &["voice cracked", "voice trembled", "voice caught"],
        all_words: &["voice", "cracked"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "voice softened",
        phrases: &["voice softened", "voice got quieter", "voice dropped", "got quieter"],
        all_words: &["voice", "softened"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "tone shifted",
        phrases: &["tone shifted", "tone changed", "voice shifted", "voice got stronger"],
        all_words: &["tone", "shifted"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "slowed down",
        phrases: &["pace slowed", "slowed way down", "talking slower"],
        all_words: &["you", "slowed", "down"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "sped up",
        phrases: &["sped up", "talking faster", "pace picked up", "rushing through"],
        all_words: &[],
        require_client_cue: true,
    },
    ObservationRule {
        label: "paused",
        phrases: &["long pause", "you paused", "that pause", "hesitated", "hesitation"],
        all_words: &["you", "paused"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "went quiet",
        phrases: &["went quiet", "got really quiet", "fell silent", "silence there"],
        all_words: &["you", "quiet"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "energy shifted",
        phrases: &["energy shifted", "energy changed", "shift in energy", "shift in your energy"],
        all_words: &["energy", "shifted"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "energy dropped",
        phrases: &["energy dropped", "energy fell", "visibly deflated", "deflated"],
        all_words: &["energy", "dropped"],
        require_client_cue: false,
    },
    ObservationRule {
        label: "came alive",
        phrases: &["came alive", "really lit up", "just lit up", "perked up", "energy rose"],
        all_words: &["you", "lit", "up"],
        require_client_cue: true,
    },
    ObservationRule {
        label: "visibly moved",
        phrases: &["visibly moved", "struck a chord", "hit home", "landed deeply"],
        all_words: &[],
        require_client_cue: false,
    },
];

const VALUE_EMOTION_ANCHORS: &[&str] = &[
    "acceptance", "accountability", "admiration", "affection", "agency", "alienation", "alignment",
    "ambition", "ambivalence", "ambivalent", "anger", "angry", "anguish", "anxiety", "anxious",
    "apathy", "appreciation", "apprehension", "ashamed", "assertive", "attachment", "authentic",
    "authenticity", "autonomy", "awe", "belonging", "betrayal", "bitter", "bitterness", "boldness",
    "boredom", "bravery", "burnout", "calling", "calm", "capable", "certainty", "closure",
    "commitment", "compassion", "compassionate", "competence", "complacency", "composure",
    "confidence", "confident", "conflict", "congruence", "connection", "contentment", "control",
    "conviction", "courage", "courageous", "creative", "creativity", "curiosity", "curious",
    "cynicism", "defeat", "defensive", "delight", "depletion", "desire", "despair", "detachment",
    "determination", "devotion", "dignity", "disappointed", "disappointment", "disconnect",
    "disconnected", "disillusioned", "disillusionment", "doubt", "dread", "eagerness", "ease",
    "elation", "embarrassment", "empathy", "empowered", "empowerment", "emptiness",
    "encouragement", "entitlement", "envious", "envy", "equanimity", "euphoria", "excitement",
    "exhaustion", "expectation", "fairness", "faith", "faithful", "fatigue", "fear", "fearful",
    "forgive", "forgiveness", "fragility", "frustrated", "frustration", "fulfilled", "fulfillment",
    "fury", "generosity", "generous", "grace", "grateful", "gratitude", "grief", "grieving",
    "grit", "guilt", "guilty", "happiness", "harmony", "healing", "heartbreak", "helpless",
    "helplessness", "hesitation", "honesty", "hope", "hopeful", "hopeless", "humble", "humility",
    "hurt", "idealism", "identity", "impatience", "imposter", "inadequacy", "inadequate",
    "independence", "indifference", "indignation", "inertia", "insecure", "insecurity",
    "inspiration", "inspired", "integrity", "intention", "intimacy", "intuition", "irritation",
    "isolated", "isolation", "jealousy", "joy", "joyful", "judgment", "justice", "kindness",
    "legacy", "loneliness", "lonely", "longing", "loss", "love", "loved", "loving", "loyalty",
    "mastery", "meaning", "meaningful", "melancholy", "mindful", "mindfulness", "mission",
    "mistrust", "motivation", "mourning", "nervous", "numbness", "obligation", "optimism",
    "overwhelm", "ownership", "pain", "panic", "paradox", "passion", "passionate", "patience",
    "patient", "peace", "peaceful", "perfectionism", "perfectionist", "persistence", "pessimism",
    "pity", "playful", "playfulness", "pleasure", "poise", "powerless", "powerlessness",
    "presence", "present", "pride", "proud", "purpose", "purposeful", "rage", "readiness",
    "reassurance", "rebellion", "recognition", "regret", "rejection", "relief", "relieved",
    "reluctance", "remorse", "renewal", "resentful", "resentment", "resignation", "resilience",
    "resilient", "resolve", "respect", "responsibility", "restless", "restlessness", "reverence",
    "rigidity", "risk", "sadness", "satisfaction", "scarcity", "scared", "security", "selfdoubt",
    "serene", "serenity", "shame", "shock", "sincerity", "skepticism", "solitude", "sorrow",
    "sovereignty", "stability", "strength", "stress", "stressed", "struggle", "stubbornness",
    "surrender", "suspicion", "sympathy", "tender", "tenderness", "terrified", "terror",
    "thankfulness", "thriving", "timidity", "tolerance", "tranquility", "trauma", "triumph",
    "trust", "trusting", "trustworthy", "turmoil", "uncertain", "uncertainty", "unease",
    "unfairness", "unheard", "unseen", "unworthy", "urgency", "validated", "validation", "values",
    "vitality", "vulnerability", "vulnerable", "warm", "weariness", "wholeness", "willingness",
    "wisdom", "wise", "withdrawal", "wonder", "worried", "worry", "worth", "worthiness", "worthy",
    "yearning", "zeal",
];

const IDENTITY_PHRASES: &[&str] = &[
    "good person",
    "bad person",
    "good enough",
    "not enough",
    "never enough",
    "too much",
    "good leader",
    "bad leader",
    "good parent",
    "bad parent",
    "good partner",
    "good friend",
    "good coach",
    "good soldier",
    "team player",
    "real me",
    "true self",
    "best self",
    "highest self",
    "who i am",
    "who you are",
    "people pleaser",
    "people pleasing",
    "control freak",
    "lone wolf",
    "black sheep",
    "proving myself",
    "proving yourself",
    "letting people down",
    "letting everyone down",
    "faking it",
    "fake it",
    "supposed to be",
    "have to be",
    "need to be",
];

const METAPHOR_WORDS: &[&str] = &[
    "rainbow", "sunshine", "sunrise", "sunset", "lightning", "thunder", "earthquake", "tsunami",
    "wildfire", "drought", "desert", "jungle", "forest", "woods", "canyon", "summit", "ridge",
    "cave", "kaleidoscope", "chameleon", "butterfly", "caterpillar", "phoenix", "dragon", "giant",
    "monster", "ghost", "puppet", "marionette", "robot", "machine", "puzzle", "jigsaw", "chess",
    "domino", "gamble", "circus", "trapeze", "backstage", "curtain", "script", "rehearsal",
    "symphony", "orchestra", "crescendo", "lullaby", "static", "beacon", "lighthouse", 
    "abyss", "adrift", "anchor", "arena", "armor", "autopilot", "avalanche", "balance", "ballast",
    "barrier", "battlefield", "beacon", "bedrock", "blanket", "blindsided", "bloom", "blossom",
    "boat", "border", "bottleneck", "boundary", "boundaries", "bridge", "bubble", "burden",
    "buried", "burn", "cage", "canvas", "capsize", "captain", "carry", "catalyst", "ceiling",
    "chain", "chapter", "charted", "chasm", "clarity", "cliff", "climb", "cloud", "cloudy",
    "cocoon", "collision", "compass", "container", "core", "corner", "cornered", "crew",
    "crossfire", "crossroads", "crumble", "crutch", "current", "curveball", "cycle", "dark",
    "darkness", "dawn", "deep", "depth", "derail", "detour", "dock", "door", "doorway", "drain",
    "drift", "drown", "echo", "eclipse", "edge", "eggshells", "ember", "empty", "energy",
    "engine", "entangled", "erosion", "exhausted", "expand", "facade", "fence", "fire",
    "firehose", "flame", "flat", "float", "flood", "flow", "fog", "foggy", "fortress",
    "foundation", "fracture", "frame", "freedom", "friction", "frozen", "fuel", "fumes", "garden",
    "gate", "gears", "glass", "gravity", "gridlock", "grip", "ground", "growth", "harbor",
    "harvest", "haze", "heart", "heavy", "heaviness", "helm", "horizon", "hollow", "hurricane",
    "iceberg", "ignite", "illusion", "island", "jammed", "journey", "juggle", "knot", "knotted",
    "labyrinth", "ladder", "landmine", "layer", "leap", "lens", "lever", "leverage", "lifeboat",
    "lifeline", "light", "lighter", "lighthouse", "limbo", "line", "load", "locked", "loop",
    "lost", "magnet", "map", "marathon", "marooned", "mask", "mast", "maze", "microscope",
    "minefield", "mirror", "momentum", "mountain", "mud", "murky", "navigate", "needle", "nest",
    "noise", "noisy", "nosedive", "numb", "oasis", "obstacle", "ocean", "open", "orbit",
    "overboard", "overwhelmed", "pace", "parachute", "path", "pathway", "pattern", "pause",
    "pendulum", "pillar", "pilot", "pivot", "plate", "plateau", "poison", "polished", "port",
    "portal", "pressure", "prism", "pull", "pulse", "push", "quicksand", "quiet", "radar",
    "release", "resistance", "rhythm", "ripple", "river", "road", "roadblock", "rock", "rocky",
    "rollercoaster", "room", "root", "rope", "rudder", "rudderless", "rust", "safety", "sail",
    "sandbox", "scaffold", "scale", "scar", "scattered", "sea", "season", "seed", "shadow",
    "shallow", "shatter", "shelter", "shield", "shift", "ship", "shipwreck", "shore", "shoulder",
    "shrink", "signal", "silence", "silo", "sink", "skin", "slack", "slippery", "smoke",
    "snapshot", "soil", "solid", "space", "spacious", "spark", "spin", "spiral", "split",
    "spotlight", "spring", "springboard", "sprint", "stage", "stagnant", "static", "steam",
    "steer", "stepping", "stillness", "stone", "storm", "stormy", "strained", "stranded",
    "stretch", "stuck", "suffocate", "summit", "surface", "swamped", "swim", "tailspin", "tangle",
    "tension", "tether", "thread", "threshold", "tide", "tight", "tightrope", "tilt", "torch",
    "track", "traffic", "trapped", "treadmill", "trenches", "trigger", "tunnel", "turbulence",
    "turbulent", "unburden", "uncharted", "undercurrent", "unfold", "unlock", "unmoored",
    "unravel", "unsettled", "uproot", "vacuum", "valley", "veil", "vessel", "vibration", "vision",
    "voice", "void", "volcano", "vortex", "voyage", "wall", "warmth", "water", "wave", "weather",
    "weave", "web", "weight", "weighted", "wheel", "whirlpool", "whirlwind", "wide", "wilderness",
    "wind", "window", "wings", "wire", "wreck", "wreckage", "yoke",
];

const METAPHOR_PHRASES: &[&str] = &[
    "six feet under",
    "buried alive",
    "buried under",
    "in over my head",
    "in over your head",
    "out of my depth",
    "out of your depth",
    "drowning in",
    "under water",
    "treading water",
    "dead in the water",
    "sink or swim",
    "thrown in the deep end",
    "deep end",
    "drinking from a firehose",
    "putting out fires",
    "fighting fires",
    "boiling the ocean",
    "pressure cooker",
    "ticking time bomb",
    "boiling point",
    "breaking point",
    "last straw",
    "straw that broke",
    "death by a thousand cuts",
    "at my wits end",
    "at the end of my rope",
    "end of my rope",
    "end of your rope",
    "stretched too thin",
    "spread too thin",
    "running on empty",
    "running on fumes",
    "burning out",
    "burned out",
    "burnt out",
    "candle at both ends",
    "pouring from an empty cup",
    "empty cup",
    "empty tank",
    "low battery",
    "losing steam",
    "running out of steam",
    "heavy lifting",
    "weight of the world",
    "weight off my shoulders",
    "weight off your shoulders",
    "weighing down",
    "monkey on my back",
    "chip on my shoulder",
    "rock bottom",
    "free fall",
    "crash and burn",
    "lost without a captain",
    "without a captain",
    "without a compass",
    "without a map",
    "without a paddle",
    "lost at sea",
    "rocking the boat",
    "same boat",
    "miss the boat",
    "burn the boats",
    "jump ship",
    "sinking ship",
    "abandon ship",
    "weathering the storm",
    "weather the storm",
    "eye of the storm",
    "calm before the storm",
    "uncharted waters",
    "rough waters",
    "calm waters",
    "swimming upstream",
    "rowing against the tide",
    "against the current",
    "ride the wave",
    "make waves",
    "north star",
    "train wreck",
    "hamster wheel",
    "rat race",
    "spinning wheels",
    "spinning my wheels",
    "spinning your wheels",
    "stuck in a rut",
    "in a rut",
    "stuck in neutral",
    "stuck in the weeds",
    "in the weeds",
    "stuck in the mud",
    "stuck in",
    "off the rails",
    "off track",
    "on track",
    "going through the motions",
    "on autopilot",
    "asleep at the wheel",
    "in the drivers seat",
    "backseat driver",
    "hitting a brick wall",
    "hitting a wall",
    "brick wall",
    "back against the wall",
    "banging my head",
    "between a rock and a hard place",
    "rock and a hard place",
    "dug myself a hole",
    "digging a hole",
    "rabbit hole",
    "vicious cycle",
    "broken record",
    "slippery slope",
    "domino effect",
    "house of cards",
    "walking on eggshells",
    "walking on thin ice",
    "skating on thin ice",
    "thin ice",
    "walking a tightrope",
    "white knuckling",
    "deer in headlights",
    "juggling chainsaws",
    "uphill battle",
    "uphill climb",
    "mountain to climb",
    "pulling teeth",
    "herding cats",
    "catch 22",
    "double bind",
    "double edged sword",
    "zero sum",
    "square one",
    "back to square one",
    "elephant in the room",
    "tip of the iceberg",
    "blind spot",
    "forest for the trees",
    "missing the forest",
    "needle in a haystack",
    "light at the end of the tunnel",
    "out of the woods",
    "writing on the wall",
    "read between the lines",
    "connect the dots",
    "big picture",
    "zooming out",
    "silver lining",
    "glass half empty",
    "glass half full",
    "dark cloud",
    "under a cloud",
    "under the microscope",
    "echo chamber",
    "red flag",
    "green light",
    "wake up call",
    "reality check",
    "gut check",
    "gut feeling",
    "gut punch",
    "line in the sand",
    "burning bridges",
    "crossing that bridge",
    "caught in the crossfire",
    "caught in the middle",
    "tug of war",
    "push and pull",
    "pushing back",
    "in the trenches",
    "moving the goalposts",
    "moving target",
    "dropped the ball",
    "balls in the air",
    "full plate",
    "plate is full",
    "wearing too many hats",
    "too many hats",
    "biting my tongue",
    "bite my tongue",
    "waiting for the other shoe",
    "other shoe to drop",
    "on the fence",
    "sitting on the fence",
    "black and white",
    "gray area",
    "all or nothing",
    "skin in the game",
    "imposter syndrome",
    "inner critic",
    "wearing a mask",
    "taking off the mask",
    "walls up",
    "letting the walls down",
    "guard up",
    "letting my guard down",
    "out of my shell",
    "shell of myself",
    "shedding skin",
    "comfort zone",
    "glass ceiling",
    "safety net",
    "without a net",
    "out on a limb",
    "playing with fire",
    "trial by fire",
    "stepping into the arena",
    "falling through the cracks",
    "slipping through the cracks",
    "band aid",
    "silver bullet",
    "sacred cow",
    "low hanging fruit",
    "drop in the bucket",
    "knot in my stomach",
    "pit in my stomach",
    "lump in my throat",
    "finding my voice",
    "lost my voice",
    "speaking my truth",
    "breathing room",
    "safe space",
    "holding space",
    "breath of fresh air",
    "second wind",
    "cloud nine",
    "eleventh hour",
    "turning point",
    "tipping point",
    "breaking through",
    "fresh start",
    "clean slate",
    "clean break",
    "turn the page",
    "new leaf",
    "next chapter",
    "open door",
    "closed door",
    "stepping stone",
    "stumbling block",
    "soft landing",
    "letting go",
    "holding on",
    "moving forward",
    "stepping back",
    "next step",
    "opening up",
    "shutting down",
    "leaning in",
    "pulling back",
    "up in the air",
    "out of gas",
];

const FIGURATIVE_PATTERNS: &[&str] = &[
    "lost without a ",
    "without a ",
    "feels like a ",
    "feel like a ",
    "felt like a ",
    "feels like ",
    "feel like ",
    "like a ",
    "as if ",
    "stuck in a ",
    "trapped in a ",
    "buried in ",
    "drowning in ",
    "swimming in ",
    "living in a ",
    "caught in a ",
    "torn between ",
    "caught between ",
    "stuck between ",
    "running from ",
    "hiding from ",
    "weight of ",
    "fear of ",
    "longing for ",
    "part of me ",
    "part of you ",
];

const MIRROR_CUES: &[&str] = &[
    "you mentioned",
    "you said",
    "you just said",
    "you called",
    "you described",
    "you named",
    "you used the word",
    "that word",
    "the word",
    "when you say",
    "sounds like",
    "i hear",
    "im hearing",
    "hearing you",
    "curious about",
    "notice that",
    "noticing",
    "resonates",
    "stands out",
];

const PHANTOM_HALLUCINATIONS: &[&str] = &[
    "thank you",
    "thanks for watching",
    "thank you for watching",
    "subscribe",
    "blank audio",
    "silence",
    "music",
    "applause",
    "inaudible",
];

pub struct ExtractedCandidate {
    pub phrase: String,
    pub category: &'static str,
    pub immediate: bool,
}

pub struct ExtractionBatch {
    pub candidates: Vec<ExtractedCandidate>,
    pub fillers: Vec<String>,
}

fn normalize_spoken_numbers(text: &str) -> String {
    text.replace("6 feet under", "six feet under")
        .replace("cloud 9", "cloud nine")
        .replace("square 1", "square one")
        .replace("11th hour", "eleventh hour")
        .replace("2nd wind", "second wind")
        .replace("50 50", "fifty fifty")
}

fn clean_whisper_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_bracket = false;
    let mut in_paren = false;

    for ch in raw.chars() {
        match ch {
            '[' => in_bracket = true,
            ']' => in_bracket = false,
            '(' => in_paren = true,
            ')' => in_paren = false,
            _ if in_bracket || in_paren => {}
            c if c.is_ascii_alphanumeric() || c == ' ' => out.push(c.to_ascii_lowercase()),
            '\'' => {}
            _ => out.push(' '),
        }
    }

    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    normalize_spoken_numbers(&collapsed)
}

fn is_stop_word(word: &str) -> bool {
    word.len() < 4 || STOP_WORDS.contains(&word)
}

fn is_value_or_emotion(word: &str) -> bool {
    if VALUE_EMOTION_ANCHORS.contains(&word) {
        return true;
    }
    for suffix in ["ful", "ness", "less", "ing", "ed", "ly"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            if stem.len() >= 3 && VALUE_EMOTION_ANCHORS.contains(&stem) {
                return true;
            }
        }
    }
    false
}

fn is_metaphor_word(word: &str) -> bool {
    if METAPHOR_WORDS.contains(&word) {
        return true;
    }
    for suffix in ["ing", "ed", "es", "s"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            if stem.len() >= 4 {
                if METAPHOR_WORDS.contains(&stem) {
                    return true;
                }
                let with_e = format!("{stem}e");
                if METAPHOR_WORDS.contains(&with_e.as_str()) {
                    return true;
                }
            }
        }
    }
    if word.len() >= 7 {
        for &root in &[
            "ship", "wreck", "anchor", "rudder", "bridge", "shadow", "spiral", "tether", "burden",
            "drown", "buried", "fire",
        ] {
            if word.contains(root) {
                return true;
            }
        }
    }
    false
}

fn matches_observation(rule: &ObservationRule, cleaned: &str, words: &[&str]) -> bool {
    if rule.require_client_cue
        && !words
            .iter()
            .any(|w| CLIENT_OBSERVATION_CUES.contains(w))
    {
        return false;
    }

    if rule.phrases.iter().any(|p| cleaned.contains(p)) {
        return true;
    }

    if !rule.all_words.is_empty()
        && rule
            .all_words
            .iter()
            .all(|needed| words.contains(needed))
    {
        return true;
    }

    false
}

fn extract_fillers(cleaned: &str, suppress_tone_fillers: bool) -> Vec<String> {
    let mut found = Vec::new();
    let mut masked = format!(" {cleaned} ");

    for &idiom in NON_FILLER_IDIOMS {
        let needle = format!(" {idiom} ");
        while let Some(pos) = masked.find(&needle) {
            let replacement = " ".repeat(needle.len());
            masked.replace_range(pos..pos + needle.len(), &replacement);
        }
    }

    for &phrase in FILLER_PHRASES {
        let needle = format!(" {phrase} ");
        while let Some(pos) = masked.find(&needle) {
            found.push(phrase.to_string());
            let replacement = " ".repeat(needle.len());
            masked.replace_range(pos..pos + needle.len(), &replacement);
        }
    }

    for &phrase in TONE_FILLER_PHRASES {
        let needle = format!(" {phrase} ");
        while let Some(pos) = masked.find(&needle) {
            if !suppress_tone_fillers {
                found.push(phrase.replace(' ', "-"));
            }
            let replacement = " ".repeat(needle.len());
            masked.replace_range(pos..pos + needle.len(), &replacement);
        }
    }

    for word in masked.split_whitespace() {
        let is_tone = TONE_FILLER_WORDS.contains(&word);
        if is_tone && suppress_tone_fillers {
            continue;
        }
        if is_tone || FILLER_WORDS.contains(&word) {
            let canonical = match word {
                "umm" => "um",
                "uhh" => "uh",
                "hmm" => "hm",
                "ok" => "okay",
                "anyways" => "anyway",
                "kinda" => "kind of",
                "sorta" => "sort of",
                "yep" | "yup" => "yeah",
                "mhm" | "mmhmm" => "mm-hmm",
                "uhhuh" => "uh-huh",
                other => other,
            };
            found.push(canonical.to_string());
        }
    }

    masked.zeroize();
    found
}

pub fn extract_all(raw_utterance: &mut String) -> ExtractionBatch {
    extract_all_with_volume(raw_utterance, false)
}

pub fn extract_all_with_volume(raw_utterance: &mut String, suppress_tone_fillers: bool) -> ExtractionBatch {
    let mut cleaned = clean_whisper_text(raw_utterance);
    raw_utterance.zeroize();

    if cleaned.is_empty()
        || PHANTOM_HALLUCINATIONS
            .iter()
            .any(|h| cleaned == *h || cleaned.starts_with(&format!("{h} {h}")))
    {
        cleaned.zeroize();
        return ExtractionBatch {
            candidates: Vec::new(),
            fillers: Vec::new(),
        };
    }

    let fillers = extract_fillers(&cleaned, suppress_tone_fillers);
    let words: Vec<&str> = cleaned.split_whitespace().collect();
    let mut results: Vec<ExtractedCandidate> = Vec::new();
    let mut seen_phrases: Vec<String> = Vec::new();

    for rule in OBSERVATION_RULES {
        if matches_observation(rule, &cleaned, &words)
            && !seen_phrases.iter().any(|p| p == rule.label)
        {
            seen_phrases.push(rule.label.to_string());
            results.push(ExtractedCandidate {
                phrase: rule.label.to_string(),
                category: "observation",
                immediate: true,
            });
        }
    }

    for phrase in IDENTITY_PHRASES {
        if cleaned.contains(phrase) && !seen_phrases.iter().any(|p| p == phrase) {
            seen_phrases.push((*phrase).to_string());
            results.push(ExtractedCandidate {
                phrase: (*phrase).to_string(),
                category: "theme",
                immediate: true,
            });
        }
    }

    for phrase in METAPHOR_PHRASES {
        if cleaned.contains(phrase)
            && !seen_phrases
                .iter()
                .any(|p| p == phrase || p.contains(phrase) || phrase.contains(p.as_str()))
        {
            seen_phrases.push((*phrase).to_string());
            results.push(ExtractedCandidate {
                phrase: (*phrase).to_string(),
                category: "metaphor",
                immediate: true,
            });
        }
    }

    for pattern in FIGURATIVE_PATTERNS {
        if let Some(pos) = cleaned.find(pattern) {
            let tail = &cleaned[pos + pattern.len()..];
            let tail_words: Vec<&str> = tail
                .split_whitespace()
                .take(3)
                .filter(|w| !is_stop_word(w))
                .take(2)
                .collect();

            if !tail_words.is_empty() {
                let prefix = pattern.trim();
                let phrase = format!("{prefix} {}", tail_words.join(" "));
                if !seen_phrases
                    .iter()
                    .any(|p| p == &phrase || p.contains(&phrase) || phrase.contains(p.as_str()))
                {
                    seen_phrases.push(phrase.clone());
                    results.push(ExtractedCandidate {
                        phrase,
                        category: "metaphor",
                        immediate: true,
                    });
                }
            }
        }
    }

    for cue in MIRROR_CUES {
        if let Some(pos) = cleaned.find(cue) {
            let tail = &cleaned[pos + cue.len()..];
            let mirrored: Vec<&str> = tail
                .split_whitespace()
                .take(6)
                .filter(|w| !is_stop_word(w))
                .take(2)
                .collect();

            if !mirrored.is_empty() {
                let phrase = mirrored.join(" ");
                if !seen_phrases.iter().any(|p| p == &phrase || p.contains(&phrase)) {
                    seen_phrases.push(phrase.clone());
                    results.push(ExtractedCandidate {
                        phrase,
                        category: "mirror",
                        immediate: true,
                    });
                }
            }
        }
    }

    for window in words.windows(2) {
        let w1 = window[0];
        let w2 = window[1];
        if !is_stop_word(w1) && !is_stop_word(w2) && w1 != w2 {
            let bigram = format!("{w1} {w2}");
            if !seen_phrases
                .iter()
                .any(|p| p == &bigram || p.contains(&bigram))
                && (is_metaphor_word(w1) || is_metaphor_word(w2))
            {
                seen_phrases.push(bigram.clone());
                results.push(ExtractedCandidate {
                    phrase: bigram,
                    category: "metaphor",
                    immediate: true,
                });
            }
        }
    }

    for &word in &words {
        if is_stop_word(word) || word.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if seen_phrases
            .iter()
            .any(|p| p == word || p.split_whitespace().any(|part| part == word))
        {
            continue;
        }

        if is_metaphor_word(word) {
            seen_phrases.push(word.to_string());
            results.push(ExtractedCandidate {
                phrase: word.to_string(),
                category: "metaphor",
                immediate: true,
            });
        } else if is_value_or_emotion(word) {
            seen_phrases.push(word.to_string());
            results.push(ExtractedCandidate {
                phrase: word.to_string(),
                category: "theme",
                immediate: true,
            });
        } else if word.len() >= 5 {
            seen_phrases.push(word.to_string());
            results.push(ExtractedCandidate {
                phrase: word.to_string(),
                category: "theme",
                immediate: false,
            });
        }
    }

    for s in &mut seen_phrases {
        s.zeroize();
    }
    cleaned.zeroize();

    ExtractionBatch {
        candidates: results,
        fillers,
    }
}

pub fn merge_batch(state: &mut VolatileSessionBuffer, mut batch: ExtractionBatch) {
    for mut filler in batch.fillers.drain(..) {
        if let Some(existing) = state
            .fillers
            .iter_mut()
            .find(|f| f.phrase.eq_ignore_ascii_case(&filler))
        {
            existing.count = existing.count.saturating_add(1);
        } else {
            state.fillers.push(FillerToken {
                phrase: filler.clone(),
                count: 1,
            });
        }
        filler.zeroize();
    }
    state
        .fillers
        .sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.phrase.cmp(&b.phrase)));

    if batch.candidates.is_empty() {
        return;
    }

    state.token_seq = state.token_seq.wrapping_add(1);
    let seq = state.token_seq;

    for existing in &mut state.tokens {
        if !existing.pinned {
            existing.warmth = (existing.warmth * 0.96).max(0.28);
        }
    }

    for mut cand in batch.candidates.drain(..) {
        if state.is_blocked(&cand.phrase) {
            cand.phrase.zeroize();
            continue;
        }

        if let Some(existing) = state
            .tokens
            .iter_mut()
            .find(|t| t.phrase.eq_ignore_ascii_case(&cand.phrase))
        {
            existing.count = existing.count.saturating_add(1);
            existing.last_seen_seq = seq;
            if matches!(cand.category, "metaphor" | "mirror" | "observation") {
                existing.category = cand.category.to_string();
            }
            let boost = match existing.category.as_str() {
                "metaphor" => 0.24,
                "observation" => 0.23,
                "mirror" => 0.22,
                _ => 0.16,
            };
            existing.warmth = (existing.warmth + boost).min(1.0);
        } else if cand.immediate || state.broad_capture {
            let base_warmth = if !cand.immediate {
                0.44
            } else {
                match cand.category {
                    "metaphor" => 0.72,
                    "observation" => 0.70,
                    "mirror" => 0.66,
                    _ => 0.58,
                }
            };
            state.tokens.push(EchoToken {
                phrase: cand.phrase.clone(),
                count: 1,
                category: cand.category.to_string(),
                warmth: base_warmth,
                pinned: false,
                last_seen_seq: seq,
            });
        } else {
            let key = cand.phrase.to_ascii_lowercase();
            let hits = {
                let entry = state.pending_counts.entry(key.clone()).or_insert(0);
                *entry = entry.saturating_add(1);
                *entry
            };
            if hits >= THEME_PROMOTION_THRESHOLD {
                state.pending_counts.remove(&key);
                state.tokens.push(EchoToken {
                    phrase: cand.phrase.clone(),
                    count: hits,
                    category: "theme".to_string(),
                    warmth: 0.56,
                    pinned: false,
                    last_seen_seq: seq,
                });
            }
        }
        cand.phrase.zeroize();
    }

    state.tokens.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.warmth.total_cmp(&a.warmth))
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| b.last_seen_seq.cmp(&a.last_seen_seq))
    });

    while state.tokens.iter().filter(|t| !t.pinned).count() > MAX_CLOUD_TOKENS {
        if let Some(pos) = state.tokens.iter().rposition(|t| !t.pinned) {
            let mut dropped = state.tokens.remove(pos);
            dropped.phrase.zeroize();
            dropped.category.zeroize();
            dropped.count.zeroize();
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_expanded_metaphors_and_parts_language() {
        let mut raw = String::from(
            "Feels like being 6 feet under while walking on eggshells, and part of me craves serenity.",
        );
        let batch = extract_all(&mut raw);

        assert!(raw.is_empty());
        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase == "six feet under" && c.category == "metaphor"));
        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase == "walking on eggshells" && c.category == "metaphor"));
        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase.starts_with("part of me") && c.category == "metaphor"));
    }

    #[test]
    fn counts_so_yeah_well_fillers_without_false_grammar_hits() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        let mut raw = String::from(
            "So, yeah, well, um, that sounds like clarity as well. So yeah.",
        );
        let batch = extract_all(&mut raw);
        merge_batch(&mut buf, batch);

        assert!(buf.fillers.iter().any(|f| f.phrase == "so" && f.count == 2));
        assert!(buf.fillers.iter().any(|f| f.phrase == "yeah" && f.count == 2));
        assert!(buf.fillers.iter().any(|f| f.phrase == "well" && f.count == 1));
        assert!(!buf.fillers.iter().any(|f| f.phrase == "like"));
    }

    #[test]
    fn surfaces_values_immediately_and_stems_metaphors_cleanly() {
        let mut raw = String::from(
            "Choosing compassion and yearning while juggling boundaries and shattering illusions.",
        );
        let batch = extract_all(&mut raw);

        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase == "compassion" && c.category == "theme" && c.immediate));
        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase == "yearning" && c.category == "theme" && c.immediate));
        assert!(batch
            .candidates
            .iter()
            .any(|c| c.phrase.contains("juggling") && c.category == "metaphor"));
    }

    #[test]
    fn session_and_global_blocks_prevent_reappearance() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        buf.dismiss_token("shipwreck");
        buf.block_permanently("autonomy");

        let mut raw = String::from("Talking about shipwreck and autonomy and clarity.");
        let batch = extract_all(&mut raw);
        merge_batch(&mut buf, batch);

        assert!(!buf.tokens.iter().any(|t| t.phrase == "shipwreck"));
        assert!(!buf.tokens.iter().any(|t| t.phrase == "autonomy"));
        assert!(buf.tokens.iter().any(|t| t.phrase == "clarity"));
    }

    #[test]
    fn catches_behavioral_and_somatic_observations() {
        let mut raw1 = String::from("You are laughing, what is the laugh about?");
        let f1 = extract_all(&mut raw1);
        assert!(f1
            .candidates
            .iter()
            .any(|c| c.phrase == "laughing" && c.category == "observation"));

        let mut raw2 = String::from("Your eyes really lit up when you said that.");
        let f2 = extract_all(&mut raw2);
        assert!(f2
            .candidates
            .iter()
            .any(|c| c.phrase == "eyes lit up" && c.category == "observation"));
    }

    #[test]
    fn catches_good_person_rainbow_and_ship_immediately() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        let mut raw = String::from("Trying to be a good person chasing a rainbow on a ship.");
        let batch = extract_all(&mut raw);
        merge_batch(&mut buf, batch);

        assert!(buf.tokens.iter().any(|t| t.phrase == "good person"));
        assert!(buf.tokens.iter().any(|t| t.phrase == "rainbow"));
        assert!(buf.tokens.iter().any(|t| t.phrase == "ship"));
    }

    #[test]
    fn focused_mode_holds_unlisted_words_until_repeated() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        buf.set_broad_capture(false);

        let mut first = String::from("Thinking about a sabbatical.");
        merge_batch(&mut buf, extract_all(&mut first));
        assert!(!buf.tokens.iter().any(|t| t.phrase == "sabbatical"));

        let mut second = String::from("That sabbatical keeps returning.");
        merge_batch(&mut buf, extract_all(&mut second));
        assert!(buf.tokens.iter().any(|t| t.phrase == "sabbatical" && t.count == 2));
    }

    #[test]
    fn blocks_non_speech_coughs_and_throat_clearing() {
        let mut buf = VolatileSessionBuffer::new(None, None);
        let mut raw = String::from("Clears his throat. Coughs. I have a lump in my throat.");
        let batch = extract_all(&mut raw);
        merge_batch(&mut buf, batch);

        for word in ["clears", "throat", "coughs"] {
            assert!(!buf.tokens.iter().any(|t| t.phrase == word), "leaked: {word}");
        }
        assert!(buf.tokens.iter().any(|t| t.phrase == "lump in my throat"));
    }

    #[test]
    fn suppresses_soft_tracking_tones_but_keeps_loud_fillers() {
        let mut soft = String::from("Yeah, hmm, mm hmm, um.");
        let soft_batch = extract_all_with_volume(&mut soft, true);
        assert!(soft_batch.fillers.iter().any(|f| f == "um"));
        assert!(!soft_batch.fillers.iter().any(|f| f == "yeah" || f == "hm" || f == "mm-hmm"));

        let mut loud = String::from("Yeah, hmm, mm hmm.");
        let loud_batch = extract_all_with_volume(&mut loud, false);
        assert!(loud_batch.fillers.iter().any(|f| f == "yeah"));
        assert!(loud_batch.fillers.iter().any(|f| f == "hm"));
        assert!(loud_batch.fillers.iter().any(|f| f == "mm-hmm"));
    }

    #[test]
    fn filters_whisper_phantom_hallucinations() {
        let mut raw = String::from("Thank you. [BLANK_AUDIO]");
        let batch = extract_all(&mut raw);
        assert!(raw.is_empty());
        assert!(batch.candidates.is_empty());
        assert!(batch.fillers.is_empty());
    }
}
