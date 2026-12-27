#include "lekhani_addon.h"

#include <fcitx-utils/log.h>
#include <fcitx-utils/utf8.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputpanel.h>
#include <fcitx/statusarea.h>
#include <fcitx/userinterfacemanager.h>
#include <algorithm>
#include <cctype>
#include <cstdlib>
#include <fstream>
#include <string>
#include <sys/wait.h>
#include <unistd.h>
#include <vector>

extern char **environ;

namespace {
constexpr const char *kLayoutNames[6] = {
    "Lekhani Phonetic (LPS)",
    "Avro Phonetic",
    "Lekhani Probaho",
    "National (Jatiya)",
    "Probhat",
    "UniJoy",
};
constexpr const char *kLayoutIds[6] = {
    "lekhani-layout-lps",
    "lekhani-layout-avro",
    "lekhani-layout-probaho",
    "lekhani-layout-national",
    "lekhani-layout-probhat",
    "lekhani-layout-unijoy",
};

bool isBypassField(const fcitx::InputContext *ic) {
    if (!ic) {
        return false;
    }
    const auto flags = ic->capabilityFlags();
    return flags.test(fcitx::CapabilityFlag::Password) ||
           flags.test(fcitx::CapabilityFlag::Sensitive) ||
           flags.test(fcitx::CapabilityFlag::Url) ||
           flags.test(fcitx::CapabilityFlag::Email);
}

std::string readActiveLayoutFromConfig() {
    std::string configPath;
    if (const char *xdg = std::getenv("XDG_CONFIG_HOME"); xdg && xdg[0] != '\0') {
        configPath = std::string(xdg) + "/lekhani/config.toml";
    } else if (const char *home = std::getenv("HOME"); home && home[0] != '\0') {
        configPath = std::string(home) + "/.config/lekhani/config.toml";
    } else {
        return {};
    }
    std::ifstream in(configPath);
    if (!in.is_open()) {
        return {};
    }
    std::string line;
    while (std::getline(in, line)) {
        auto pos = line.find("active_layout");
        if (pos == std::string::npos) {
            continue;
        }
        auto prefix = line.substr(0, pos);
        if (prefix.find('#') != std::string::npos) {
            continue;
        }
        auto eq = line.find('=', pos + 13);
        if (eq == std::string::npos) {
            continue;
        }
        auto q1 = line.find('"', eq + 1);
        if (q1 == std::string::npos) {
            continue;
        }
        auto q2 = line.find('"', q1 + 1);
        if (q2 == std::string::npos) {
            continue;
        }
        return line.substr(q1 + 1, q2 - q1 - 1);
    }
    return {};
}

void spawnSettings(const char *tab) {
    // Prepare argv and envp before fork() so the child performs only async-signal-safe calls.
    std::vector<std::string> envStorage;
    if (environ) {
        for (char **e = environ; *e != nullptr; ++e) {
            std::string_view entry(*e);
            if (tab && tab[0] != '\0' && entry.rfind("LEKHANI_TAB=", 0) == 0) {
                continue;
            }
            envStorage.emplace_back(entry);
        }
    }
    if (tab && tab[0] != '\0') {
        envStorage.emplace_back(std::string("LEKHANI_TAB=") + tab);
    }
    std::vector<char *> envp;
    envp.reserve(envStorage.size() + 1);
    for (auto &s : envStorage) {
        envp.push_back(s.data());
    }
    envp.push_back(nullptr);

    const char *argv[] = {"lekhani-settings", nullptr};
    pid_t pid = fork();
    if (pid == 0) {
        pid_t grandchild = fork();
        if (grandchild == 0) {
            setsid();
            execvpe("lekhani-settings", const_cast<char *const *>(argv), envp.data());
            _exit(127);
        }
        _exit(grandchild < 0 ? 1 : 0);
    } else if (pid > 0) {
        int status = 0;
        waitpid(pid, &status, 0);
    }
}
} // namespace

namespace fcitx {

class LekhaniCandidateWord : public CandidateWord {
public:
    LekhaniCandidateWord(Text text, size_t index, LekhaniState *state)
        : CandidateWord(std::move(text)), index_(index), state_(state) {}

    void select(InputContext *ic) const override {
        if (isBypassField(ic)) {
            if (state_) {
                state_->reset();
            }
            return;
        }
        if (state_ && state_->engine()) {
            lekhani_engine_select_candidate(state_->engine(), index_);
            state_->updateUI();
        }
    }

private:
    size_t index_;
    LekhaniState *state_;
};

class LekhaniRetroCandidateWord : public CandidateWord {
public:
    LekhaniRetroCandidateWord(Text text, std::string replacement, uint32_t backspaceCount, LekhaniState *state)
        : CandidateWord(std::move(text)), replacement_(std::move(replacement)), backspaceCount_(backspaceCount), state_(state) {}

    void select(InputContext *ic) const override {
        if (!ic) return;
        if (isBypassField(ic)) {
            if (state_) {
                state_->reset();
            }
            return;
        }
        if (backspaceCount_ > 0) {
            ic->deleteSurroundingText(-static_cast<int>(backspaceCount_), static_cast<int>(backspaceCount_));
        }
        if (!replacement_.empty()) {
            ic->commitString(replacement_);
        }
        if (state_) {
            state_->updateUI();
        }
    }

private:
    std::string replacement_;
    uint32_t backspaceCount_;
    LekhaniState *state_;
};

class LekhaniCandidateList : public CommonCandidateList {
public:
    LekhaniCandidateList() {
        setPageSize(5);
        setLabels({ "1", "2", "3", "4", "5" });
    }
};

LekhaniState::LekhaniState(InputContext *ic, LekhaniAddon *addon)
    : ic_(ic), addon_(addon), engine_(lekhani_engine_new()) {}

LekhaniState::~LekhaniState() {
    if (engine_) {
        lekhani_engine_free(engine_);
        engine_ = nullptr;
    }
}

void LekhaniState::reset() {
    if (engine_) {
        lekhani_engine_reset(engine_);
    }
    updateUI();
}

void LekhaniState::updateUI() {
    if (!ic_ || !engine_) {
        return;
    }

    if (isBypassField(ic_)) {
        lekhani_engine_reset(engine_);
        ic_->inputPanel().setClientPreedit(Text());
        ic_->inputPanel().setAuxUp(Text());
        ic_->inputPanel().setCandidateList(nullptr);
        ic_->updatePreedit();
        ic_->updateUserInterface(UserInterfaceComponent::InputPanel);
        return;
    }

    // 1. Commit text if any
    const char *commit = lekhani_engine_get_commit_text(engine_);
    if (commit && commit[0] != '\0') {
        ic_->commitString(commit);
        lekhani_engine_clear_commit_text(engine_);
    }

    // 2. Client Preedit & Aux Preedit
    const char *preedit = lekhani_engine_get_preedit_text(engine_);
    const char *aux = lekhani_engine_get_auxiliary_text(engine_);

    if (preedit && preedit[0] != '\0') {
        Text preeditText(preedit, TextFormatFlag::Underline);
        preeditText.setCursor(preeditText.textLength());
        ic_->inputPanel().setClientPreedit(preeditText);
    } else {
        ic_->inputPanel().setClientPreedit(Text());
    }

    if (aux && aux[0] != '\0') {
        ic_->inputPanel().setAuxUp(Text(aux));
    } else {
        ic_->inputPanel().setAuxUp(Text());
    }
    ic_->updatePreedit();

    // 3. Candidate List
    size_t candidateCount = lekhani_engine_get_candidate_count(engine_);
    if (candidateCount > 0) {
        auto candidateList = std::make_unique<LekhaniCandidateList>();
        size_t selectedIdx = lekhani_engine_get_selected_candidate_index(engine_);
        bool isPrediction = lekhani_engine_is_prediction_mode(engine_);
        bool isNavigated = lekhani_engine_is_prediction_navigated(engine_);

        for (size_t i = 0; i < candidateCount; ++i) {
            const char *cand = lekhani_engine_get_candidate_at(engine_, i);
            if (cand) {
                candidateList->append(std::make_unique<LekhaniCandidateWord>(
                    Text(cand), i, this
                ));
            }
        }
        if (lekhani_engine_is_horizontal_candidates(engine_)) {
            candidateList->setLayoutHint(CandidateLayoutHint::Horizontal);
        } else {
            candidateList->setLayoutHint(CandidateLayoutHint::Vertical);
        }
        if (isPrediction && !isNavigated) {
            candidateList->setGlobalCursorIndex(-1);
        } else {
            candidateList->setGlobalCursorIndex(static_cast<int>(selectedIdx));
        }
        ic_->inputPanel().setCandidateList(std::move(candidateList));
    } else {
        // Project "পশ্চাৎ-শোধন": Check for retroactive correction if idle and surrounding text is available
        bool hasRetro = false;
        if (!isBypassField(ic_) && !lekhani_engine_is_active(engine_) && ic_->surroundingText().isValid()) {
            const auto &surr = ic_->surroundingText();
            const std::string &text = surr.text();
            size_t cursor = surr.cursor();
            size_t textLenChars = utf8::lengthValidated(text);
            if (cursor > 0 && textLenChars != utf8::INVALID_LENGTH && cursor <= textLenChars) {
                ssize_t byteLen = utf8::ncharByteLength(text.begin(), cursor);
                if (byteLen > 0 && static_cast<size_t>(byteLen) <= text.size()) {
                    std::string ctxBefore = text.substr(0, static_cast<size_t>(byteLen));
                    const char *retroJson = lekhani_engine_get_retro_correction(engine_, ctxBefore.c_str());
                    if (retroJson && retroJson[0] != '\0') {
                        const char *replacement = lekhani_engine_get_retro_replacement(engine_);
                        uint32_t backspaceCount = lekhani_engine_get_retro_chars_to_backspace(engine_);
                        if (replacement && replacement[0] != '\0') {
                            auto candidateList = std::make_unique<LekhaniCandidateList>();
                            std::string label = std::string("পশ্চাৎ-শোধন: ") + replacement;
                            candidateList->append(std::make_unique<LekhaniRetroCandidateWord>(
                                Text(label), replacement, backspaceCount, this
                            ));
                            if (lekhani_engine_is_horizontal_candidates(engine_)) {
                                candidateList->setLayoutHint(CandidateLayoutHint::Horizontal);
                            } else {
                                candidateList->setLayoutHint(CandidateLayoutHint::Vertical);
                            }
                            candidateList->setGlobalCursorIndex(0);
                            ic_->inputPanel().setCandidateList(std::move(candidateList));
                            hasRetro = true;
                        }
                    }
                }
            }
        }
        if (!hasRetro) {
            ic_->inputPanel().setCandidateList(nullptr);
        }
    }

    ic_->updateUserInterface(UserInterfaceComponent::InputPanel);
}

LekhaniAddon::LekhaniAddon(Instance *instance)
    : instance_(instance),
      factory_([this](InputContext &ic) {
          return new LekhaniState(&ic, this);
      }) {
    instance_->inputContextManager().registerProperty("lekhaniState", &factory_);

    layoutMenuAction_.setShortText("Layout");
    layoutMenuAction_.setLongText("Switch Lekhani Layout");
    layoutMenuAction_.setIcon("input-keyboard");
    layoutMenuAction_.setMenu(&layoutMenu_);
    instance_->userInterfaceManager().registerAction("lekhani-layout-menu", &layoutMenuAction_);

    for (size_t i = 0; i < layoutActions_.size(); ++i) {
        auto act = std::make_unique<SimpleAction>();
        act->setShortText(kLayoutNames[i]);
        act->setCheckable(true);
        const char *layoutName = kLayoutNames[i];
        act->connect<SimpleAction::Activated>([this, layoutName](InputContext *ic) {
            if (!ic) {
                return;
            }
            auto *state = ic->propertyFor(&factory_);
            if (state && state->engine()) {
                lekhani_engine_set_layout(state->engine(), layoutName);
                state->reset();
                syncLayoutMenuChecked(ic, layoutName);
            }
        });
        instance_->userInterfaceManager().registerAction(kLayoutIds[i], act.get());
        layoutMenu_.addAction(act.get());
        layoutActions_[i] = std::move(act);
    }

    viewerAction_.setShortText("Layout Viewer");
    viewerAction_.setLongText("Open Keyboard Layout Viewer");
    viewerAction_.setIcon("input-keyboard");
    viewerAction_.connect<SimpleAction::Activated>([](InputContext *) {
        spawnSettings("viewer");
    });
    instance_->userInterfaceManager().registerAction("lekhani-viewer", &viewerAction_);

    settingsAction_.setShortText("Lekhani Settings");
    settingsAction_.setLongText("Open Lekhani Keyboard Settings");
    settingsAction_.setIcon("lekhani");
    settingsAction_.connect<SimpleAction::Activated>([](InputContext *) {
        spawnSettings(nullptr);
    });
    instance_->userInterfaceManager().registerAction("lekhani-settings", &settingsAction_);
}

void LekhaniAddon::syncLayoutMenuChecked(InputContext *ic, const std::string &active) {
    for (size_t i = 0; i < layoutActions_.size(); ++i) {
        if (layoutActions_[i]) {
            layoutActions_[i]->setChecked(active == kLayoutNames[i]);
            layoutActions_[i]->update(ic);
        }
    }
    layoutMenuAction_.update(ic);
    ic->updateUserInterface(UserInterfaceComponent::StatusArea);
}

void LekhaniAddon::activate(const InputMethodEntry &entry, InputContextEvent &event) {
    auto *ic = event.inputContext();
    ic->statusArea().addAction(StatusGroup::InputMethod, &layoutMenuAction_);
    ic->statusArea().addAction(StatusGroup::InputMethod, &viewerAction_);
    ic->statusArea().addAction(StatusGroup::InputMethod, &settingsAction_);
    ic->updateUserInterface(UserInterfaceComponent::StatusArea);
    auto *state = ic->propertyFor(&factory_);
    if (state && state->engine()) {
        lekhani_engine_reload_config(state->engine());
        std::string lowerName(entry.uniqueName());
        std::transform(lowerName.begin(), lowerName.end(), lowerName.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        std::string activeLayout;
        if (lowerName.find("probhat") != std::string::npos) {
            activeLayout = "Probhat";
        } else if (lowerName.find("national") != std::string::npos || lowerName.find("jatiya") != std::string::npos) {
            activeLayout = "National (Jatiya)";
        } else if (lowerName.find("unijoy") != std::string::npos) {
            activeLayout = "UniJoy";
        } else if (lowerName.find("probaho") != std::string::npos) {
            activeLayout = "Lekhani Probaho";
        } else if (lowerName.find("borno") != std::string::npos) {
            activeLayout = "Borno";
        } else if (lowerName.find("lps") != std::string::npos || lowerName.find("lekhaniphonetic") != std::string::npos) {
            activeLayout = "Lekhani Phonetic (LPS)";
        } else if (lowerName.find("avro") != std::string::npos) {
            activeLayout = "Avro Phonetic";
        }
        if (!activeLayout.empty()) {
            lekhani_engine_set_layout(state->engine(), activeLayout.c_str());
        } else {
            // If the entry is generic ("lekhani"), lekhani_engine_reload_config already applied active_layout from config.
            activeLayout = readActiveLayoutFromConfig();
        }
        state->reset();
        syncLayoutMenuChecked(ic, activeLayout);
    }
}

void LekhaniAddon::deactivate(const InputMethodEntry &entry, InputContextEvent &event) {
    FCITX_UNUSED(entry);
    auto *state = event.inputContext()->propertyFor(&factory_);
    if (state) {
        state->reset();
    }
}

void LekhaniAddon::reset(const InputMethodEntry &entry, InputContextEvent &event) {
    FCITX_UNUSED(entry);
    auto *state = event.inputContext()->propertyFor(&factory_);
    if (state) {
        state->reset();
    }
}

void LekhaniAddon::keyEvent(const InputMethodEntry &entry, KeyEvent &keyEvent) {
    FCITX_UNUSED(entry);
    auto *ic = keyEvent.inputContext();
    auto *state = ic->propertyFor(&factory_);
    if (!state || !state->engine()) {
        return;
    }

    if (isBypassField(ic)) {
        if (lekhani_engine_is_active(state->engine())) {
            state->reset();
        }
        return;
    }

    uint32_t sym = keyEvent.rawKey().sym();
    uint32_t code = keyEvent.rawKey().code();
    uint32_t states = static_cast<uint32_t>(keyEvent.rawKey().states());
    bool isRelease = keyEvent.isRelease();

    bool handled = lekhani_engine_process_key(
        state->engine(), sym, code, states, isRelease
    );

    state->updateUI();

    if (handled) {
        keyEvent.filterAndAccept();
    }
}

FCITX_ADDON_FACTORY(LekhaniEngineFactory);

} // namespace fcitx
