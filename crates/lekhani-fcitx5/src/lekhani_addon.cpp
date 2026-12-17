#include "lekhani_addon.h"

#include <fcitx-utils/log.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputpanel.h>
#include <fcitx/statusarea.h>
#include <fcitx/userinterfacemanager.h>
#include <cstdlib>
#include <string>
#include <unistd.h>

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

void spawnSettings(const char *tab) {
    pid_t pid = fork();
    if (pid == 0) {
        setsid();
        if (tab && tab[0] != '\0') {
            setenv("LEKHANI_TAB", tab, 1);
        }
        const char *argv[] = {"lekhani-settings", nullptr};
        execvp("lekhani-settings", const_cast<char *const *>(argv));
        _exit(127);
    }
}
} // namespace

namespace fcitx {

class LekhaniCandidateWord : public CandidateWord {
public:
    LekhaniCandidateWord(Text text, size_t index, LekhaniState *state)
        : CandidateWord(std::move(text)), index_(index), state_(state) {}

    void select(InputContext *ic) const override {
        FCITX_UNUSED(ic);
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
        if (!lekhani_engine_is_active(engine_) && ic_->surroundingText().isValid()) {
            const auto &surr = ic_->surroundingText();
            size_t cursor = surr.cursor();
            if (cursor > 0 && cursor <= surr.text().size()) {
                std::string ctxBefore = surr.text().substr(0, cursor);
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
        std::string_view name = entry.uniqueName();
        if (name.find("Probhat") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "Probhat");
        } else if (name.find("National") != std::string_view::npos || name.find("Jatiya") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "National (Jatiya)");
        } else if (name.find("Unijoy") != std::string_view::npos || name.find("UniJoy") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "UniJoy");
        } else if (name.find("Probaho") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "Lekhani Probaho");
        } else if (name.find("Borno") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "Borno");
        } else if (name.find("LPS") != std::string_view::npos || name.find("LekhaniPhonetic") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "Lekhani Phonetic (LPS)");
        } else if (name.find("Avro") != std::string_view::npos) {
            lekhani_engine_set_layout(state->engine(), "Avro Phonetic");
        }
        // If the entry is generic ("lekhani"), lekhani_engine_reload_config already applied active_layout from config.
        state->reset();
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
