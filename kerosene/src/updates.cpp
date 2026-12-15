// Kerosene - the update check, VI offline build: Kerosene never goes online. The check is off and does nothing;
// the version comparison below is kept for the menu's banner.
#include "kerosene.h"

#include <atomic>
#include <cctype>
#include <cstdlib>
#include <cstring>


namespace updates {
namespace {
constexpr double kDelay = 6.0;  // seconds after start: after the ready notification, off the start's busiest frames

enum class Run { Idle, Busy, Done };
std::atomic<int> g_run{int(Run::Idle)};
char g_tag[64] = {};        // the latest release's tag (the thread writes it before g_run turns Done)
char g_from[48] = {};       // which server answered
bool g_enabled = false;
bool g_told = false;        // the notification, once a start
bool g_read = false;        // this check's answer has been read (tick)
double g_startAt = -1.0;
State g_state = State::Unknown;

// ---- versions -------------------------------------------------------------------------------------------------------
struct Version {
    int major = 0, minor = 0, patch = 0;
    std::string pre;  // "alpha", "beta.2", "" for a release
};

// "v0.11.0-alpha", "0.10.2", "V1.2.3-rc.1+build": false for anything else (a page, an error, an empty answer).
bool parse(const std::string& in, Version* v) {
    std::string s = util::trim(in);
    if (!s.empty() && (s[0] == 'v' || s[0] == 'V')) s.erase(0, 1);
    if (s.empty() || !std::isdigit((unsigned char)s[0])) return false;
    const size_t plus = s.find('+');
    if (plus != std::string::npos) s.erase(plus);
    const size_t dash = s.find('-');
    const std::string core = s.substr(0, dash);
    v->pre = dash == std::string::npos ? std::string() : s.substr(dash + 1);
    int parts[3] = {0, 0, 0}, n = 0;
    size_t i = 0;
    while (i < core.size() && n < 3) {
        if (!std::isdigit((unsigned char)core[i])) return false;
        long x = 0;
        while (i < core.size() && std::isdigit((unsigned char)core[i])) {
            x = x * 10 + (core[i++] - '0');
            if (x > 100000) return false;
        }
        parts[n++] = int(x);
        if (i < core.size()) {
            if (core[i] != '.') return false;
            ++i;
        }
    }
    if (n < 2 || i < core.size()) return false;  // at least MAJOR.MINOR, nothing left over
    for (char c : v->pre)
        if (!std::isalnum((unsigned char)c) && c != '.' && c != '-') return false;
    v->major = parts[0];
    v->minor = parts[1];
    v->patch = parts[2];
    return true;
}

// Semantic versioning's order: the numbers, then a pre-release below its release (0.11.0-alpha < 0.11.0), and
// pre-releases by their dot-separated parts (alpha < alpha.2 < beta < rc).
int compare(const Version& a, const Version& b) {
    if (a.major != b.major) return a.major < b.major ? -1 : 1;
    if (a.minor != b.minor) return a.minor < b.minor ? -1 : 1;
    if (a.patch != b.patch) return a.patch < b.patch ? -1 : 1;
    if (a.pre == b.pre) return 0;
    if (a.pre.empty()) return 1;
    if (b.pre.empty()) return -1;
    const std::vector<std::string> pa = util::split(a.pre, '.'), pb = util::split(b.pre, '.');
    for (size_t i = 0; i < pa.size() && i < pb.size(); ++i) {
        const bool na = !pa[i].empty() && pa[i].find_first_not_of("0123456789") == std::string::npos;
        const bool nb = !pb[i].empty() && pb[i].find_first_not_of("0123456789") == std::string::npos;
        if (na && nb) {
            const long x = std::atol(pa[i].c_str()), y = std::atol(pb[i].c_str());
            if (x != y) return x < y ? -1 : 1;
        } else if (na != nb) {
            return na ? -1 : 1;  // numbers sort before words
        } else if (pa[i] != pb[i]) {
            return pa[i] < pb[i] ? -1 : 1;
        }
    }
    return pa.size() == pb.size() ? 0 : pa.size() < pb.size() ? -1 : 1;
}

// The "tag_name" of a release in JSON (Forgejo and GitHub both use it).
std::string tagFromJson(const std::string& body) {
    const size_t k = body.find("\"tag_name\"");
    if (k == std::string::npos) return {};
    size_t i = body.find(':', k + 10);
    if (i == std::string::npos) return {};
    i = body.find('"', i);
    if (i == std::string::npos) return {};
    const size_t e = body.find('"', i + 1);
    if (e == std::string::npos || e - i - 1 > 40) return {};
    return body.substr(i + 1, e - i - 1);
}

// The tag at the end of a GitHub /releases/tag/<tag> address.
std::string tagFromLocation(const std::string& loc) {
    const size_t k = loc.find("/releases/tag/");
    if (k == std::string::npos) return {};
    std::string t = loc.substr(k + 14);
    const size_t q = t.find_first_of("?#/");
    if (q != std::string::npos) t.erase(q);
    return t.size() <= 40 ? t : std::string();
}

// VI offline build: the update check never goes online. It finishes at once with no answer.
bool launch() {
    g_run.store(int(Run::Done), std::memory_order_release);
    return true;
}

void finish() {
    Version cur, latest;
    if (!g_tag[0] || !parse(KEROSENE_VERSION_STRING, &cur) || !parse(g_tag, &latest)) {
        g_state = State::Unknown;
        util::log("updates: no release version could be read (offline, or the servers didn't answer); nothing said");
        return;
    }
    const int c = compare(latest, cur);
    g_state = c > 0 ? State::Outdated : State::UpToDate;
    util::log("updates: the latest release is %s (from %s), this is v%s: %s", g_tag, g_from, KEROSENE_VERSION_STRING,
              c > 0 ? "an update is out" : c == 0 ? "up to date" : "this build is newer");
    if (g_state == State::Outdated && !g_told) {
        g_told = true;
        // Under Wine the Kerosene folder has update.sh for Linux beside update.bat (0.12.1).
        util::notify(wine::scripts(i18n::tr("Kerosene %s is out (you have v%s): kerosene.gg/download, or update.bat in the Kerosene folder")).c_str(),
                     latestText().c_str(), KEROSENE_VERSION_STRING);
    }
}
}  // namespace

bool& enabled() { return g_enabled; }
State state() { return g_state; }
std::string latestText() {
    if (!g_tag[0]) return {};
    return (g_tag[0] == 'v' || g_tag[0] == 'V') ? std::string(g_tag) : "v" + std::string(g_tag);
}
std::string status() {
    switch (g_state) {
        case State::UpToDate: return latestText() + " " + i18n::tr("(up to date)");
        case State::Outdated: return latestText() + " " + i18n::tr("(update out)");
        default: break;
    }
    if (!g_enabled) return i18n::tr("off");
    if (g_run.load() == int(Run::Busy)) return i18n::tr("checking...");
    if (g_run.load() == int(Run::Done)) return i18n::tr("couldn't check");
    return i18n::tr("soon");
}

void tick(double now) {
    if (g_startAt < 0.0) g_startAt = now + kDelay;
    const int run = g_run.load(std::memory_order_acquire);
    if (run == int(Run::Idle) && g_enabled && now >= g_startAt) {
        g_read = false;
        g_run.store(int(Run::Busy));
        if (!launch()) {
            g_run.store(int(Run::Done));
            util::log("updates: couldn't start the check");
        }
    } else if (run == int(Run::Done) && !g_read) {
        g_read = true;
        finish();
    }
    ui::settings.versionState = g_enabled ? int(g_state) : 0;
}

void checkNow() {
    if (g_run.load() == int(Run::Busy)) return;
    g_tag[0] = 0;
    g_from[0] = 0;
    g_state = State::Unknown;
    g_startAt = util::now();
    g_run.store(int(Run::Idle));
}

bool newer(const std::string& a, const std::string& b) {
    Version x, y;
    return parse(a, &x) && parse(b, &y) && compare(x, y) > 0;
}
bool valid(const std::string& tag) {
    Version v;
    return parse(tag, &v);
}
}  // namespace updates
