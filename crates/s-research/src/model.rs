//! Types shared with the desktop shell and, through it, the Research Studio. Times are UTC ms. Every list that can
//! grow has a cap in [`crate::limits`]; every value that comes from the network is cleaned before it lands here.
use serde::{Deserialize, Serialize};
use specta::Type;

// ── modes and budgets ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResMode")]
pub enum Mode {
    /// one query, a few links, nothing opened
    Quick,
    /// a few queries, sources opened and quoted
    Standard,
    /// user-set scope, sub-questions, more sources, bounded time
    Deep,
    /// official documentation, GitHub repositories, releases, licences
    Developer,
    /// scholarly metadata (DOI, authors, venue, abstract, open access)
    Academic,
    /// one page the user chose in S Browser (only the text they sent)
    Page,
}

/// Hard limits of one research run. Every number is enforced by the engine; reaching one stops the run as `Partial`
/// with the reason, never silently continues.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResBudget")]
pub struct Budget {
    /// search / metadata queries sent to providers
    pub queries: u32,
    /// sources kept in the registry
    pub sources: u32,
    /// pages / documents actually downloaded
    pub fetches: u32,
    /// downloads at the same time
    pub concurrency: u32,
    /// bytes of one response (after decompression)
    pub max_response: u32,
    /// bytes of all responses together
    pub max_total: u32,
    /// wall-clock seconds of the whole run
    pub seconds: u32,
    /// every network request (queries + downloads + redirects)
    pub requests: u32,
    /// model requests the user may approve for this research (each one still asks)
    pub ai_requests: u32,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResProviderId")]
pub enum ProviderId {
    Brave,
    Tavily,
    Openalex,
    Crossref,
    Arxiv,
    Github,
}

impl ProviderId {
    pub const ALL: [ProviderId; 6] = [
        ProviderId::Brave,
        ProviderId::Tavily,
        ProviderId::Openalex,
        ProviderId::Crossref,
        ProviderId::Arxiv,
        ProviderId::Github,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderId::Brave => "brave",
            ProviderId::Tavily => "tavily",
            ProviderId::Openalex => "openalex",
            ProviderId::Crossref => "crossref",
            ProviderId::Arxiv => "arxiv",
            ProviderId::Github => "github",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
    pub fn kind(self) -> ProviderKind {
        match self {
            ProviderId::Brave | ProviderId::Tavily => ProviderKind::Web,
            ProviderId::Openalex | ProviderId::Crossref | ProviderId::Arxiv => {
                ProviderKind::Academic
            }
            ProviderId::Github => ProviderKind::Developer,
        }
    }
    /// A key is required before anything is sent.
    pub fn needs_key(self) -> bool {
        matches!(self, ProviderId::Brave | ProviderId::Tavily)
    }
    /// A key is accepted and raises the provider's limits.
    pub fn takes_key(self) -> bool {
        matches!(
            self,
            ProviderId::Brave | ProviderId::Tavily | ProviderId::Openalex | ProviderId::Github
        )
    }
    pub fn host(self) -> &'static str {
        match self {
            ProviderId::Brave => "api.search.brave.com",
            ProviderId::Tavily => "api.tavily.com",
            ProviderId::Openalex => "api.openalex.org",
            ProviderId::Crossref => "api.crossref.org",
            ProviderId::Arxiv => "export.arxiv.org",
            ProviderId::Github => "api.github.com",
        }
    }
    /// How the provider charges, as its own published terms said when S was built (2026-12). S never sees a balance.
    pub fn pricing(self) -> Pricing {
        match self {
            ProviderId::Brave => Pricing::Metered,
            ProviderId::Tavily => Pricing::FreeTier,
            ProviderId::Openalex => Pricing::FreeTier,
            ProviderId::Crossref | ProviderId::Arxiv | ProviderId::Github => Pricing::Free,
        }
    }
    /// Smallest gap between two requests to the provider (its published limit, rounded up).
    pub fn spacing_ms(self) -> u64 {
        match self {
            // "no more than one request every three seconds" (arXiv API Terms of Use)
            ProviderId::Arxiv => 3100,
            // public pool: 1 query request / s, concurrency 1 (Crossref access documentation)
            ProviderId::Crossref => 1100,
            // unauthenticated search: 10 / minute (GitHub REST documentation)
            ProviderId::Github => 6100,
            ProviderId::Openalex => 250,
            ProviderId::Brave | ProviderId::Tavily => 1100,
        }
    }
    /// Search results this provider's terms forbid storing (Brave Search API Terms §3(b)(i)): kept in memory for the
    /// run only; a page S opened itself is S's own copy of that page, not a search result.
    pub fn transient_results(self) -> bool {
        self == ProviderId::Brave
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResProviderKind")]
pub enum ProviderKind {
    Web,
    Academic,
    Developer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResPricing")]
pub enum Pricing {
    Free,
    /// free up to a monthly or daily allowance, then paid
    FreeTier,
    /// every request is billed (a monthly credit may cover some)
    Metered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResProviderState")]
pub enum ProviderState {
    Available,
    /// needs a key the user has not stored, or the user turned it off
    NotConfigured,
    /// the provider refused the stored key (401/403)
    AuthRequired,
    /// the provider said "too many requests" (429) during this S session
    RateLimited,
    /// the last request failed for another reason (network, 5xx)
    Unavailable,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResProvider")]
pub struct ProviderInfo {
    pub id: ProviderId,
    pub kind: ProviderKind,
    pub state: ProviderState,
    pub enabled: bool,
    pub needs_key: bool,
    pub takes_key: bool,
    pub has_key: bool,
    pub pricing: Pricing,
    pub host: String,
    pub spacing_ms: u32,
    pub transient: bool,
    /// i18n key of the last problem, if any
    pub last_error: Option<String>,
}

/// Providers whose official documentation could not be read when S was built: not implemented, shown as such.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResUnsupported")]
pub struct Unsupported {
    pub name: String,
    pub reason_key: String,
}

// ── plan ──

#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResPageInput")]
pub struct PageInput {
    pub url: String,
    pub title: String,
    /// only what the user selected or confirmed; never the DOM, forms or cookies
    pub text: String,
    /// the page was open in a private window: refused before anything is stored
    pub private: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResPlanInput")]
pub struct PlanInput {
    pub question: String,
    pub purpose: String,
    pub mode: Mode,
    pub subtopics: Vec<String>,
    /// empty: the planner proposes them from the question and sub-topics
    pub queries: Vec<String>,
    /// empty: the defaults of the mode among the usable providers
    pub providers: Vec<ProviderId>,
    /// addresses the user adds themselves (opened like any other source)
    pub urls: Vec<String>,
    pub project_id: Option<String>,
    pub collection_id: Option<String>,
    /// language of S's own texts in the report (the sources stay in theirs)
    pub lang: String,
    /// Deep mode only: the user may lower (never raise above the mode's) limits
    pub max_sources: Option<u32>,
    pub max_minutes: Option<u32>,
    pub page: Option<PageInput>,
}

/// What leaves the computer for one provider, exactly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSharing")]
pub struct Sharing {
    pub provider: ProviderId,
    pub host: String,
    pub queries: Vec<String>,
    /// the most requests this research may send there
    pub max_requests: u32,
    pub pricing: Pricing,
    pub with_key: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResPlan")]
pub struct Plan {
    pub question: String,
    pub purpose: String,
    pub mode: Mode,
    pub subtopics: Vec<String>,
    pub queries: Vec<String>,
    pub providers: Vec<ProviderId>,
    pub urls: Vec<String>,
    pub project_id: Option<String>,
    pub collection_id: Option<String>,
    pub lang: String,
    pub budget: Budget,
    pub sharing: Vec<Sharing>,
    /// hosts of the user's own addresses (opened directly, not through a provider)
    pub direct_hosts: Vec<String>,
    pub page: Option<PageSource>,
    /// SHA-256 over everything above: the approval is bound to it
    pub hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResPageSource")]
pub struct PageSource {
    pub url: String,
    pub title: String,
    pub chars: u32,
    pub sha256: String,
}

// ── session ──

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResStage")]
pub enum Stage {
    Draft,
    Planned,
    AwaitingApproval,
    Searching,
    Fetching,
    Extracting,
    Comparing,
    Synthesizing,
    Completed,
    Partial,
    Cancelled,
    Failed,
}

impl Stage {
    pub fn running(self) -> bool {
        matches!(
            self,
            Stage::Searching
                | Stage::Fetching
                | Stage::Extracting
                | Stage::Comparing
                | Stage::Synthesizing
        )
    }
    pub fn finished(self) -> bool {
        matches!(
            self,
            Stage::Completed | Stage::Partial | Stage::Cancelled | Stage::Failed
        )
    }
}

/// Progress counts only work S knows it has to do; there is no estimated percentage or time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResProgress")]
pub struct Progress {
    pub queries_done: u32,
    pub queries_total: u32,
    pub fetches_done: u32,
    pub fetches_total: u32,
    /// host being contacted (never a path or query)
    pub current_host: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResUsage")]
pub struct Usage {
    pub queries: u32,
    pub requests: u32,
    pub bytes: f64,
    pub ai_requests: u32,
    /// per provider, in order of first use
    pub per_provider: Vec<(ProviderId, u32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResLogLine")]
pub struct LogLine {
    pub at: f64,
    /// i18n key
    pub key: String,
    /// host, provider or source id; never a full URL with its query
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSourceKind")]
pub enum SourceKind {
    Web,
    Paper,
    Preprint,
    Repository,
    Documentation,
    Pdf,
    /// a page the user sent from S Browser
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResAccess")]
pub enum Access {
    /// only the provider's result (title, link, snippet): the page was not opened
    SnippetOnly,
    /// only bibliographic metadata
    MetadataOnly,
    /// metadata plus the abstract the provider returned; the full text was not read
    AbstractOnly,
    /// the page or document was downloaded and its text extracted
    Opened,
    /// the text the user sent from S Browser
    Provided,
    /// the page needs JavaScript; its static HTML holds almost no text
    Dynamic,
    /// refused by S's own network policy (private address, scheme, port, content type)
    Blocked,
    /// the server asked for a login or payment (401/402/403)
    Restricted,
    Failed,
    /// not opened because the budget ran out
    Skipped,
}

impl Access {
    pub fn read(self) -> bool {
        matches!(self, Access::Opened | Access::Provided)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResMark")]
pub enum Mark {
    Important,
    /// the user says this is official / primary
    Official,
    Excluded,
}

/// One explainable observation. No hidden score: the Studio lists these as they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[serde(rename = "ResCriterion")]
pub enum Criterion {
    /// a DOI that resolves in the provider's metadata
    ScholarlyMetadata,
    /// the user marked it official / primary
    MarkedOfficial,
    /// the repository the source belongs to (developer research)
    Repository,
    PublishedDate,
    NoDate,
    /// query words found in the title or text
    Relevance {
        matched: u32,
        total: u32,
    },
    /// another source in this research carries the same DOI or title
    SameWorkElsewhere {
        count: u32,
    },
    /// provider says open access
    OpenAccess,
    /// count reported by the provider; not a measure of truth
    CitedBy {
        count: u32,
    },
    Archived,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResRepo")]
pub struct RepoInfo {
    pub full_name: String,
    pub stars: Option<u32>,
    pub license: Option<String>,
    pub archived: bool,
    pub pushed_at: Option<String>,
    pub latest_release: Option<String>,
    pub release_date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSource")]
pub struct Source {
    /// `S1`, `S2` … unique inside its research
    pub id: String,
    pub url: String,
    pub canonical_url: Option<String>,
    pub doi: Option<String>,
    pub title: String,
    pub publisher: Option<String>,
    pub authors: Vec<String>,
    /// as stated by the page's own metadata or the provider; never guessed
    pub published: Option<String>,
    pub updated: Option<String>,
    pub venue: Option<String>,
    pub year: Option<u32>,
    pub retrieved_at: Option<f64>,
    pub kind: SourceKind,
    pub access: Access,
    /// i18n key explaining a blocked / failed / skipped access
    pub access_reason: Option<String>,
    pub provider: Option<ProviderId>,
    /// the provider's own result text (search snippet)
    pub snippet: Option<String>,
    pub abstract_text: Option<String>,
    pub open_access: Option<bool>,
    /// open-access full-text address the provider named
    pub oa_url: Option<String>,
    pub citation_count: Option<u32>,
    pub repo: Option<RepoInfo>,
    pub headings: Vec<String>,
    /// characters of extracted text kept for this research
    pub text_chars: u32,
    pub criteria: Vec<Criterion>,
    pub mark: Option<Mark>,
    /// search result of a provider whose terms forbid storing results: dropped when the research is saved
    pub transient: bool,
    pub added_by_user: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResEvidence")]
pub struct Evidence {
    /// `E1` …
    pub id: String,
    pub source_id: String,
    pub heading: Option<String>,
    /// verbatim, short (≤ `limits::QUOTE`)
    pub quote: String,
    /// position of the sentence in the extracted text (characters)
    pub at: u32,
    /// query words in the sentence
    pub matched: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResCiteStatus")]
pub enum CiteStatus {
    /// the cited source was read and the quoted words were found in it
    Verified,
    /// the cited source was read; no quote to check
    SourceRead,
    /// the quoted words were not found in the cited source
    QuoteNotFound,
    /// the source was only a search result or metadata: it was not read
    NotRead,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResCite")]
pub struct Cite {
    pub source_id: String,
    pub evidence_id: Option<String>,
    pub status: CiteStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResClaimKind")]
pub enum ClaimKind {
    Finding,
    Conflict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResClaim")]
pub struct Claim {
    pub kind: ClaimKind,
    pub text: String,
    pub cites: Vec<Cite>,
    /// the model cited ids that are not in this research (removed from `cites`)
    pub unknown_cites: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[serde(rename = "ResSynthesis")]
pub enum Synthesis {
    /// built by S from quotes; no model wrote any sentence
    Deterministic,
    Model {
        provider: String,
        model: String,
        external: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResReport")]
pub struct Report {
    pub title: String,
    pub question: String,
    pub scope: String,
    pub summary: String,
    pub claims: Vec<Claim>,
    pub limitations: Vec<String>,
    pub open_questions: Vec<String>,
    pub conclusion: String,
    /// source ids in the order they are listed
    pub references: Vec<String>,
    pub synthesis: Synthesis,
    /// the research did not finish (cancelled, budget, failures)
    pub partial: bool,
    pub edited: bool,
    pub updated_at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResAnswer")]
pub struct Answer {
    pub question: String,
    pub text: String,
    pub claims: Vec<Claim>,
    pub provider: String,
    pub model: String,
    pub external: bool,
    pub at: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSessionSummary")]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub mode: Mode,
    pub stage: Stage,
    pub created_at: f64,
    pub updated_at: f64,
    pub sources: u32,
    pub read: u32,
    pub has_report: bool,
    pub collection_id: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSession")]
pub struct Session {
    pub id: String,
    pub stage: Stage,
    pub plan: Plan,
    pub created_at: f64,
    pub updated_at: f64,
    pub progress: Progress,
    pub usage: Usage,
    pub sources: Vec<Source>,
    pub evidence: Vec<Evidence>,
    pub report: Option<Report>,
    pub answers: Vec<Answer>,
    pub notes: String,
    pub log: Vec<LogLine>,
    /// i18n key of why the run stopped early
    pub stop_reason: Option<String>,
    /// Knowledge note the user saved this research to
    pub note_id: Option<String>,
    /// `provider|query` pairs already sent (a continued run does not send them again)
    #[serde(default)]
    pub done_queries: Vec<String>,
}

impl Session {
    pub fn summary(&self) -> SessionSummary {
        SessionSummary {
            id: self.id.clone(),
            title: self.plan.question.clone(),
            mode: self.plan.mode,
            stage: self.stage,
            created_at: self.created_at,
            updated_at: self.updated_at,
            sources: self.sources.len() as u32,
            read: self.sources.iter().filter(|s| s.access.read()).count() as u32,
            has_report: self.report.is_some(),
            collection_id: self.plan.collection_id.clone(),
            project_id: self.plan.project_id.clone(),
        }
    }
}

// ── collections ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResCollection")]
pub struct Collection {
    pub id: String,
    pub title: String,
    pub description: String,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
    pub created_at: f64,
    pub updated_at: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResCollectionInput")]
pub struct CollectionInput {
    pub title: String,
    pub description: String,
    pub project_id: Option<String>,
    pub tags: Vec<String>,
    pub notes: String,
}

// ── settings ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[serde(rename = "ResSettings")]
pub struct Settings {
    /// keep finished research in S (off: a run is dropped when the Studio forgets it)
    pub history: bool,
    /// 0 = keep until the user deletes it
    pub retention_days: u32,
    /// keep extracted page text so reports can be checked again later
    pub keep_text: bool,
    /// providers the user turned off
    pub disabled: Vec<ProviderId>,
    /// Island notice when a research finishes (no question, no address)
    pub notify: bool,
    /// Home cards (ongoing / recent research)
    pub home: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            history: true,
            retention_days: 0,
            keep_text: true,
            disabled: Vec::new(),
            notify: true,
            home: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResStatus")]
pub struct Status {
    pub settings: Settings,
    pub providers: Vec<ProviderInfo>,
    pub unsupported: Vec<Unsupported>,
    /// the research that is running now, if any (one at a time)
    pub active: Option<SessionSummary>,
    pub sessions: u32,
    pub collections: u32,
    /// bytes of kept page text
    pub text_bytes: f64,
    /// requests per provider since S started (this process)
    pub usage: Vec<(ProviderId, u32)>,
}

/// One page of the session list.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResSessionPage")]
pub struct SessionPage {
    pub items: Vec<SessionSummary>,
    pub total: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
#[serde(rename = "ResExportFormat")]
pub enum ExportFormat {
    Markdown,
    Text,
    Html,
    Json,
}
