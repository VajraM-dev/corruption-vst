# CORRUPT VST Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a dual shift-register MIDI effect VST3 plugin in JUCE 7 that generates and mutates MIDI note sequences via a probabilistic corruption engine.

**Architecture:** Pure-C++ engine layer (Sequencer + CorruptionEngine, zero JUCE deps) owned by a JUCE PluginProcessor that drives sample-accurate MIDI output. A custom LookAndFeel handles all painting; PluginEditor only does layout and wiring.

**Tech Stack:** JUCE 7 (C:\JUCE), C++17, VS2022, VST3, Ableton Live (primary test host)

---

## Project Structure

```
corrupt/Source/
├── engine/
│   ├── Sequencer.h/.cpp          ← pure C++ step data, playhead, mutation dispatch
│   └── CorruptionEngine.h/.cpp   ← mutation math, PRNG, scale constraints
├── PluginProcessor.h/.cpp        ← JUCE bridge: owns engine, drives MIDI, APVTS
├── PluginEditor.h/.cpp           ← layout + SequencerDisplayComponent (inner class)
└── CorruptLookAndFeel.h/.cpp     ← all visual styling, embedded fonts

corrupt/Builds/VisualStudio2022/
├── corrupt.sln
├── corrupt_SharedCode.vcxproj    ← add new .cpp files here under <ItemGroup>
└── corrupt_VST3.vcxproj
```

## Build Command

Open VS2022, File → Open → Solution → `corrupt/Builds/VisualStudio2022/corrupt.sln`. Build with **Ctrl+Shift+B** (Debug|x64). The `.vst3` output lands in `corrupt/Builds/VisualStudio2022/x64/Debug/VST3/corrupt.vst3`.

Or from a VS2022 Developer Command Prompt:
```
msbuild corrupt\Builds\VisualStudio2022\corrupt.sln /p:Configuration=Debug /p:Platform=x64 /m /nologo /verbosity:minimal
```

---

## Task 0: Git Init + Fix MIDI Effect Plugin Settings

**Files:**
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj`
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_VST3.vcxproj`
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_StandalonePlugin.vcxproj`

The boilerplate has `JucePlugin_IsMidiEffect=0` and `JucePlugin_ProducesMidiOutput=0` hardcoded in the vcxproj PreprocessorDefinitions. These must be 1 or the plugin won't appear in Ableton's MIDI effect rack and will try to process audio.

- [ ] **Step 1: Init git repo**

```bash
cd /c/Prathamesh/Codes/corrupt_vst
git init
git add corrupt/ ai_reference_docs/ docs/ CLAUDE.md
git commit -m "chore: initial JUCE boilerplate"
```

- [ ] **Step 2: Fix MIDI effect flags in corrupt_SharedCode.vcxproj**

In `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj`, do a global find+replace (the string appears 4 times — Debug ClCompile, Debug ResourceCompile, Release ClCompile, Release ResourceCompile):

Replace: `JucePlugin_WantsMidiInput=0;JucePlugin_ProducesMidiOutput=0;JucePlugin_IsMidiEffect=0`
With:    `JucePlugin_WantsMidiInput=0;JucePlugin_ProducesMidiOutput=1;JucePlugin_IsMidiEffect=1`

- [ ] **Step 3: Fix MIDI effect flags in corrupt_VST3.vcxproj**

Same find+replace (2 times — Debug and Release ClCompile + ResourceCompile each):

Replace: `JucePlugin_WantsMidiInput=0;JucePlugin_ProducesMidiOutput=0;JucePlugin_IsMidiEffect=0`
With:    `JucePlugin_WantsMidiInput=0;JucePlugin_ProducesMidiOutput=1;JucePlugin_IsMidiEffect=1`

- [ ] **Step 4: Fix MIDI effect flags in corrupt_StandalonePlugin.vcxproj**

Same find+replace.

- [ ] **Step 5: Build and verify**

Build in VS2022 (Ctrl+Shift+B).
Expected: Build succeeds (0 errors). Ignore warnings about unused variables.

- [ ] **Step 6: Commit**

```bash
git add corrupt/Builds/
git commit -m "chore: configure plugin as MIDI effect (IsMidiEffect=1, ProducesMidiOutput=1)"
```

---

## Task 1: Sequencer Engine

**Files:**
- Create: `corrupt/Source/engine/Sequencer.h`
- Create: `corrupt/Source/engine/Sequencer.cpp`
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj` (add to ItemGroup)

- [ ] **Step 1: Create `corrupt/Source/engine/Sequencer.h`**

```cpp
#pragma once
#include <array>
#include <cstdint>
#include <random>

struct Step {
    uint8_t pitch       = 60;   // MIDI note number 0–127
    bool    gate        = true;
    uint8_t velocity    = 100;  // 0–127
    float   swingOffset = 0.0f; // beats offset, -0.5 to +0.5
};

class Sequencer {
public:
    static constexpr int MAX_STEPS = 8;

    std::array<Step, MAX_STEPS> steps;

    void randomise(std::mt19937& rng, int scaleIndex, int keyIndex, int octaveRange);
    void advance();
    void reset();
    void setLength(int length);
    void toggleGate(int stepIndex);

    const Step& currentStep() const { return steps[current_]; }
    int  currentStepIndex()   const { return current_; }
    int  getLength()          const { return length_; }

private:
    int length_  = 8;
    int current_ = 0;
};
```

- [ ] **Step 2: Create `corrupt/Source/engine/Sequencer.cpp`**

```cpp
#include "Sequencer.h"

// Scale intervals: semitone offsets from root note
// Indices match CorruptionEngine's scaleIndex:
// 0=Minor, 1=Major, 2=Dorian, 3=Phrygian, 4=Lydian,
// 5=Mixolydian, 6=Pentatonic, 7=Blues, 8=HarmonicMinor,
// 9=WholeTone, 10=Chromatic
static const int SCALE_DATA[][12] = {
    {0,2,3,5,7,8,10, -1},   // Minor
    {0,2,4,5,7,9,11, -1},   // Major
    {0,2,3,5,7,9,10, -1},   // Dorian
    {0,1,3,5,7,8,10, -1},   // Phrygian
    {0,2,4,6,7,9,11, -1},   // Lydian
    {0,2,4,5,7,9,10, -1},   // Mixolydian
    {0,2,4,7,9,  -1, -1},   // Pentatonic
    {0,3,5,6,7,10, -1, -1}, // Blues
    {0,2,3,5,7,8,11, -1},   // Harmonic Minor
    {0,2,4,6,8,10, -1, -1}, // Whole Tone
    {0,1,2,3,4,5,6,7,8,9,10,11}, // Chromatic
};
static const int SCALE_SIZES[] = {7,7,7,7,7,7,5,6,7,6,12};

static uint8_t randomPitch(std::mt19937& rng, int scaleIndex, int keyIndex, int octaveRange)
{
    // octaveRange: 1=one octave, 2=two, 3=three, 4=four
    // Root notes start at C3 (MIDI 48)
    int rootMidi = 48 + keyIndex; // keyIndex: 0=C, 1=C#, ... 11=B
    int scaleSize = SCALE_SIZES[scaleIndex];
    int totalNotes = scaleSize * octaveRange;

    std::uniform_int_distribution<int> dist(0, totalNotes - 1);
    int idx = dist(rng);
    int octave = idx / scaleSize;
    int degree = idx % scaleSize;
    uint8_t note = static_cast<uint8_t>(rootMidi + octave * 12 + SCALE_DATA[scaleIndex][degree]);
    return std::min(note, uint8_t(127));
}

void Sequencer::randomise(std::mt19937& rng, int scaleIndex, int keyIndex, int octaveRange)
{
    std::uniform_int_distribution<int> velDist(64, 127);
    std::uniform_real_distribution<float> swingDist(-0.1f, 0.1f);
    std::bernoulli_distribution gateDist(0.75); // 75% gates on

    for (auto& step : steps) {
        step.pitch       = randomPitch(rng, scaleIndex, keyIndex, octaveRange);
        step.gate        = gateDist(rng);
        step.velocity    = static_cast<uint8_t>(velDist(rng));
        step.swingOffset = swingDist(rng);
    }
}

void Sequencer::advance()
{
    current_ = (current_ + 1) % length_;
}

void Sequencer::reset()
{
    current_ = 0;
}

void Sequencer::setLength(int length)
{
    length_ = std::clamp(length, 1, MAX_STEPS);
    if (current_ >= length_)
        current_ = 0;
}

void Sequencer::toggleGate(int stepIndex)
{
    if (stepIndex >= 0 && stepIndex < MAX_STEPS)
        steps[stepIndex].gate = !steps[stepIndex].gate;
}
```

- [ ] **Step 3: Register new files in corrupt_SharedCode.vcxproj**

In `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj`, find the `<ItemGroup>` containing `PluginProcessor.cpp` and add:

```xml
    <ClCompile Include="..\..\Source\engine\Sequencer.cpp"/>
```

Also find the `<ItemGroup>` containing `PluginProcessor.h` (ClInclude) and add:

```xml
    <ClInclude Include="..\..\Source\engine\Sequencer.h"/>
```

- [ ] **Step 4: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 5: Commit**

```bash
git add corrupt/Source/engine/ corrupt/Builds/
git commit -m "feat: add Sequencer engine class"
```

---

## Task 2: PluginProcessor — MIDI Output + Host Clock

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`

This task wires one Sequencer to the JUCE processBlock loop. It reads the DAW playhead, advances the sequencer on step boundaries, and outputs MIDI note-on/note-off.

**Clock math:** For a given clock division `D` steps per beat (e.g. 1/16 = 4), the current step index is `floor(ppqPosition * D)`. A step boundary is crossed when this value changes from one block to the next.

- [ ] **Step 1: Replace `corrupt/Source/PluginProcessor.h`**

```cpp
#pragma once
#include <JuceHeader.h>
#include "engine/Sequencer.h"

struct DisplayState {
    std::array<bool,    8> gatesA    = {};
    std::array<uint8_t, 8> velA      = {};
    int  playheadA  = 0;
    int  lenA       = 8;
    float masterCorrupt = 0.0f;
};

class CorruptAudioProcessor : public juce::AudioProcessor
{
public:
    CorruptAudioProcessor();
    ~CorruptAudioProcessor() override;

    void prepareToPlay(double sampleRate, int samplesPerBlock) override;
    void releaseResources() override;

   #ifndef JucePlugin_PreferredChannelConfigurations
    bool isBusesLayoutSupported(const BusesLayout& layouts) const override;
   #endif

    void processBlock(juce::AudioBuffer<float>&, juce::MidiBuffer&) override;

    juce::AudioProcessorEditor* createEditor() override;
    bool hasEditor() const override;

    const juce::String getName() const override;
    bool acceptsMidi()  const override;
    bool producesMidi() const override;
    bool isMidiEffect() const override;
    double getTailLengthSeconds() const override;

    int getNumPrograms() override;
    int getCurrentProgram() override;
    void setCurrentProgram(int index) override;
    const juce::String getProgramName(int index) override;
    void changeProgramName(int index, const juce::String& newName) override;

    void getStateInformation(juce::MemoryBlock& destData) override;
    void setStateInformation(const void* data, int sizeInBytes) override;

    // UI reads this on the message thread (30fps timer)
    DisplayState getDisplayState() const;

    // UI calls these
    void setSeqALength(int len);
    void resetPlayheads();
    void toggleStepA(int idx);

private:
    Sequencer seqA_;
    std::mt19937 rng_{ std::random_device{}() };

    double sampleRate_ = 44100.0;

    // Clock tracking
    int    midiChannel_     = 1;    // 1–16
    int    clockDivIndex_   = 2;    // 0=1/4, 1=1/8, 2=1/16, 3=1/32, 4=1/8T
    double stepsPerBeat_    = 4.0;  // derived from clockDivIndex_

    int64_t lastStepA_       = -1;
    uint8_t lastNoteA_       = 0;
    bool    noteAOn_         = false;

    // Display double-buffer
    DisplayState displayBuf_[2];
    std::atomic<int> displayReadIdx_{ 0 };

    void updateDisplayState();
    void sendNoteOff(juce::MidiBuffer& midi, int sampleOffset, uint8_t note, int channel);
    void sendNoteOn(juce::MidiBuffer& midi, int sampleOffset, uint8_t note, uint8_t vel, int channel);

    static double clockDivToStepsPerBeat(int idx);

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(CorruptAudioProcessor)
};
```

- [ ] **Step 2: Replace `corrupt/Source/PluginProcessor.cpp`**

```cpp
#include "PluginProcessor.h"
#include "PluginEditor.h"
#include <cmath>

CorruptAudioProcessor::CorruptAudioProcessor()
#ifndef JucePlugin_PreferredChannelConfigurations
    : AudioProcessor(BusesProperties())
#endif
{
    seqA_.randomise(rng_, 0, 0, 2); // Minor, C, 2 octaves
}

CorruptAudioProcessor::~CorruptAudioProcessor() {}

//==============================================================================
const juce::String CorruptAudioProcessor::getName() const { return JucePlugin_Name; }
bool CorruptAudioProcessor::acceptsMidi()  const { return false; }
bool CorruptAudioProcessor::producesMidi() const { return true; }
bool CorruptAudioProcessor::isMidiEffect() const { return true; }
double CorruptAudioProcessor::getTailLengthSeconds() const { return 0.0; }
int  CorruptAudioProcessor::getNumPrograms() { return 1; }
int  CorruptAudioProcessor::getCurrentProgram() { return 0; }
void CorruptAudioProcessor::setCurrentProgram(int) {}
const juce::String CorruptAudioProcessor::getProgramName(int) { return {}; }
void CorruptAudioProcessor::changeProgramName(int, const juce::String&) {}

//==============================================================================
void CorruptAudioProcessor::prepareToPlay(double sampleRate, int)
{
    sampleRate_     = sampleRate;
    stepsPerBeat_   = clockDivToStepsPerBeat(clockDivIndex_);
    lastStepA_      = -1;
    noteAOn_        = false;
}

void CorruptAudioProcessor::releaseResources() {}

#ifndef JucePlugin_PreferredChannelConfigurations
bool CorruptAudioProcessor::isBusesLayoutSupported(const BusesLayout&) const
{
    return true; // MIDI effect: no audio buses needed
}
#endif

//==============================================================================
void CorruptAudioProcessor::processBlock(juce::AudioBuffer<float>& buffer,
                                          juce::MidiBuffer& midiMessages)
{
    buffer.clear();
    midiMessages.clear();

    auto* playHead = getPlayHead();
    if (!playHead) return;

    auto posInfo = playHead->getPosition();
    if (!posInfo.hasValue()) return;
    if (!posInfo->getIsPlaying()) return;

    auto ppqOpt = posInfo->getPpqPosition();
    if (!ppqOpt.hasValue()) return;

    double ppqStart = *ppqOpt;
    int    numSamples = buffer.getNumSamples();
    double beatsPerSample = posInfo->getBpm().hasValue()
        ? (*posInfo->getBpm() / 60.0) / sampleRate_
        : 120.0 / 60.0 / sampleRate_;

    for (int s = 0; s < numSamples; ++s)
    {
        double ppqNow = ppqStart + s * beatsPerSample;
        int64_t stepNow = static_cast<int64_t>(std::floor(ppqNow * stepsPerBeat_));

        if (stepNow != lastStepA_)
        {
            // Send note-off for previous step
            if (noteAOn_)
            {
                sendNoteOff(midiMessages, s, lastNoteA_, midiChannel_);
                noteAOn_ = false;
            }

            // Advance sequencer (skip on very first step to avoid spurious advance)
            if (lastStepA_ != -1)
            {
                // Check if we wrapped (cycle complete) — trigger could go here later
                seqA_.advance();
            }
            lastStepA_ = stepNow;

            const Step& step = seqA_.currentStep();
            if (step.gate)
            {
                sendNoteOn(midiMessages, s, step.pitch, step.velocity, midiChannel_);
                lastNoteA_ = step.pitch;
                noteAOn_   = true;
            }
        }
    }

    updateDisplayState();
}

//==============================================================================
void CorruptAudioProcessor::sendNoteOff(juce::MidiBuffer& midi, int offset,
                                         uint8_t note, int channel)
{
    midi.addEvent(juce::MidiMessage::noteOff(channel, note), offset);
}

void CorruptAudioProcessor::sendNoteOn(juce::MidiBuffer& midi, int offset,
                                        uint8_t note, uint8_t vel, int channel)
{
    midi.addEvent(juce::MidiMessage::noteOn(channel, note, vel), offset);
}

double CorruptAudioProcessor::clockDivToStepsPerBeat(int idx)
{
    // 0=1/4  1=1/8  2=1/16  3=1/32  4=1/8T
    static const double table[] = { 1.0, 2.0, 4.0, 8.0, 3.0 };
    return table[std::clamp(idx, 0, 4)];
}

//==============================================================================
void CorruptAudioProcessor::updateDisplayState()
{
    int writeIdx = 1 - displayReadIdx_.load();
    auto& buf = displayBuf_[writeIdx];

    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        buf.gatesA[i] = seqA_.steps[i].gate;
        buf.velA[i]   = seqA_.steps[i].velocity;
    }
    buf.playheadA   = seqA_.currentStepIndex();
    buf.lenA        = seqA_.getLength();
    buf.masterCorrupt = 0.0f;

    displayReadIdx_.store(writeIdx);
}

DisplayState CorruptAudioProcessor::getDisplayState() const
{
    return displayBuf_[displayReadIdx_.load()];
}

//==============================================================================
void CorruptAudioProcessor::setSeqALength(int len) { seqA_.setLength(len); }
void CorruptAudioProcessor::resetPlayheads()        { seqA_.reset(); lastStepA_ = -1; }
void CorruptAudioProcessor::toggleStepA(int idx)    { seqA_.toggleGate(idx); }

//==============================================================================
bool CorruptAudioProcessor::hasEditor() const { return true; }
juce::AudioProcessorEditor* CorruptAudioProcessor::createEditor()
{
    return new CorruptAudioProcessorEditor(*this);
}

void CorruptAudioProcessor::getStateInformation(juce::MemoryBlock&) {}
void CorruptAudioProcessor::setStateInformation(const void*, int) {}

//==============================================================================
juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    return new CorruptAudioProcessor();
}
```

- [ ] **Step 3: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 4: Commit**

```bash
git add corrupt/Source/PluginProcessor.h corrupt/Source/PluginProcessor.cpp
git commit -m "feat: PluginProcessor MIDI output with host clock"
```

---

## Task 3: Minimal Editor + SequencerDisplayComponent

**Files:**
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

The editor polls a 30fps timer, reads the display state from the processor, and repaints the step grid. `SequencerDisplayComponent` is an inner class — it lives inside PluginEditor.h because it has no life outside the editor.

- [ ] **Step 1: Replace `corrupt/Source/PluginEditor.h`**

```cpp
#pragma once
#include <JuceHeader.h>
#include "PluginProcessor.h"

// Step cell grid for one sequencer row
class SequencerDisplayComponent : public juce::Component
{
public:
    std::function<void(int)> onStepClicked;

    void setDisplayState(const std::array<bool, 8>& gates,
                         const std::array<uint8_t, 8>& velocities,
                         int playhead, int length)
    {
        gates_     = gates;
        velocities_= velocities;
        playhead_  = playhead;
        length_    = length;
        repaint();
    }

    void paint(juce::Graphics& g) override
    {
        int w = getWidth() / 8;
        int h = getHeight();

        for (int i = 0; i < 8; ++i)
        {
            juce::Rectangle<int> cell(i * w, 0, w - 2, h);
            bool active = (i == playhead_);
            bool inRange = (i < length_);
            bool gate    = gates_[i];

            float alpha = inRange ? 1.0f : 0.2f;
            g.setOpacity(alpha);

            // Background
            g.setColour(gate ? juce::Colour(0xFFD8D8D8) : juce::Colour(0xFF141414));
            g.fillRect(cell);

            // Border
            g.setColour(active ? juce::Colours::white : juce::Colour(0xFF2A2A2A));
            g.drawRect(cell, active ? 2 : 1);

            // Velocity bar (bottom 25%)
            if (gate && inRange) {
                float velFrac = velocities_[i] / 127.0f;
                int barH = static_cast<int>(h * 0.25f * velFrac);
                g.setColour(juce::Colour(0x404A4A4A));
                g.fillRect(cell.getX(), cell.getBottom() - barH, cell.getWidth(), barH);
            }

            g.setOpacity(1.0f);
        }
    }

    void mouseUp(const juce::MouseEvent& e) override
    {
        int idx = e.x / (getWidth() / 8);
        if (idx >= 0 && idx < 8 && onStepClicked)
            onStepClicked(idx);
    }

private:
    std::array<bool, 8>     gates_      = {};
    std::array<uint8_t, 8>  velocities_ = {};
    int playhead_ = 0;
    int length_   = 8;
};

//==============================================================================
class CorruptAudioProcessorEditor : public juce::AudioProcessorEditor,
                                     public juce::Timer
{
public:
    explicit CorruptAudioProcessorEditor(CorruptAudioProcessor&);
    ~CorruptAudioProcessorEditor() override;

    void paint(juce::Graphics&) override;
    void resized() override;
    void timerCallback() override;

private:
    CorruptAudioProcessor& audioProcessor;

    SequencerDisplayComponent seqDisplay_;

    juce::TextButton lenUpA_  { "+" };
    juce::TextButton lenDownA_{ "-" };
    juce::TextButton resetBtn_{ "RST" };
    juce::Label      lenLabelA_;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(CorruptAudioProcessorEditor)
};
```

- [ ] **Step 2: Replace `corrupt/Source/PluginEditor.cpp`**

```cpp
#include "PluginProcessor.h"
#include "PluginEditor.h"

CorruptAudioProcessorEditor::CorruptAudioProcessorEditor(CorruptAudioProcessor& p)
    : AudioProcessorEditor(&p), audioProcessor(p)
{
    setSize(720, 460);

    // Wire step click
    seqDisplay_.onStepClicked = [this](int idx) {
        audioProcessor.toggleStepA(idx);
    };

    // Len buttons
    lenUpA_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqALength(state.lenA + 1);
    };
    lenDownA_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqALength(state.lenA - 1);
    };

    resetBtn_.onClick = [this]() {
        audioProcessor.resetPlayheads();
    };

    lenLabelA_.setJustificationType(juce::Justification::centred);

    addAndMakeVisible(seqDisplay_);
    addAndMakeVisible(lenUpA_);
    addAndMakeVisible(lenDownA_);
    addAndMakeVisible(resetBtn_);
    addAndMakeVisible(lenLabelA_);

    startTimerHz(30);
}

CorruptAudioProcessorEditor::~CorruptAudioProcessorEditor()
{
    stopTimer();
}

void CorruptAudioProcessorEditor::timerCallback()
{
    auto state = audioProcessor.getDisplayState();

    seqDisplay_.setDisplayState(state.gatesA, state.velA,
                                 state.playheadA, state.lenA);

    lenLabelA_.setText(juce::String(state.lenA), juce::dontSendNotification);
}

void CorruptAudioProcessorEditor::paint(juce::Graphics& g)
{
    g.fillAll(juce::Colour(0xFF0A0A0A));

    g.setColour(juce::Colour(0xFFE0E0E0));
    g.setFont(20.0f);
    g.drawText("CORRUPT", getLocalBounds().removeFromTop(50),
               juce::Justification::centred);
}

void CorruptAudioProcessorEditor::resized()
{
    auto area = getLocalBounds();

    // Header
    area.removeFromTop(50);

    // Seq A display: full width minus 80px for len controls
    auto seqRow = area.removeFromTop(60);
    auto lenControls = seqRow.removeFromRight(80);
    seqDisplay_.setBounds(seqRow.reduced(4));

    lenLabelA_.setBounds(lenControls.removeFromTop(20));
    lenUpA_.setBounds(lenControls.removeFromTop(20).reduced(2));
    lenDownA_.setBounds(lenControls.removeFromTop(20).reduced(2));

    area.removeFromTop(8);
    resetBtn_.setBounds(area.removeFromTop(24).removeFromLeft(60).translated(8, 0));
}
```

- [ ] **Step 3: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 4: Load in Ableton and verify Sprint 1 behavior**

1. Open Ableton Live
2. Rescan VST3 plugins (Preferences → Plugins → Rescan)
3. Add CORRUPT to a MIDI track's effects chain
4. Route the MIDI track output to a synth instrument
5. Press Play
6. Expected: hear a sequence, step highlight moves, LEN +/- buttons change the loop length, RST resets the playhead, clicking a step toggles its gate

- [ ] **Step 5: Commit**

```bash
git add corrupt/Source/PluginEditor.h corrupt/Source/PluginEditor.cpp
git commit -m "feat: sprint 1 complete — single sequencer with MIDI output and step display"
```

---

## Task 4: CorruptionEngine

**Files:**
- Create: `corrupt/Source/engine/CorruptionEngine.h`
- Create: `corrupt/Source/engine/CorruptionEngine.cpp`
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj`

- [ ] **Step 1: Create `corrupt/Source/engine/CorruptionEngine.h`**

```cpp
#pragma once
#include "Sequencer.h"
#include <random>

class CorruptionEngine {
public:
    CorruptionEngine();

    void mutate(Sequencer& seq,
                float masterRate,
                float pitchRate,
                float gateRate,
                float velRate,
                float swingRate,
                int scaleIndex,
                int keyIndex,
                int octaveRange);

private:
    std::mt19937 rng_;

    uint8_t randomPitch(int scaleIndex, int keyIndex, int octaveRange);
};
```

- [ ] **Step 2: Create `corrupt/Source/engine/CorruptionEngine.cpp`**

```cpp
#include "CorruptionEngine.h"
#include <algorithm>

// Shared scale table (same layout as Sequencer.cpp)
static const int SCALE_DATA[][12] = {
    {0,2,3,5,7,8,10, -1},   // Minor
    {0,2,4,5,7,9,11, -1},   // Major
    {0,2,3,5,7,9,10, -1},   // Dorian
    {0,1,3,5,7,8,10, -1},   // Phrygian
    {0,2,4,6,7,9,11, -1},   // Lydian
    {0,2,4,5,7,9,10, -1},   // Mixolydian
    {0,2,4,7,9,  -1, -1},   // Pentatonic
    {0,3,5,6,7,10, -1, -1}, // Blues
    {0,2,3,5,7,8,11, -1},   // Harmonic Minor
    {0,2,4,6,8,10, -1, -1}, // Whole Tone
    {0,1,2,3,4,5,6,7,8,9,10,11}, // Chromatic
};
static const int SCALE_SIZES[] = {7,7,7,7,7,7,5,6,7,6,12};

CorruptionEngine::CorruptionEngine()
    : rng_(std::random_device{}())
{}

uint8_t CorruptionEngine::randomPitch(int scaleIndex, int keyIndex, int octaveRange)
{
    int rootMidi  = 48 + keyIndex;
    int scaleSize = SCALE_SIZES[scaleIndex];
    int total     = scaleSize * octaveRange;

    std::uniform_int_distribution<int> dist(0, total - 1);
    int idx    = dist(rng_);
    int octave = idx / scaleSize;
    int degree = idx % scaleSize;
    int note   = rootMidi + octave * 12 + SCALE_DATA[scaleIndex][degree];
    return static_cast<uint8_t>(std::clamp(note, 0, 127));
}

void CorruptionEngine::mutate(Sequencer& seq,
                               float masterRate,
                               float pitchRate,
                               float gateRate,
                               float velRate,
                               float swingRate,
                               int scaleIndex,
                               int keyIndex,
                               int octaveRange)
{
    std::uniform_real_distribution<float> coin(0.0f, 1.0f);
    std::uniform_int_distribution<int>    velDelta(-20, 20);
    std::uniform_real_distribution<float> swingDelta(-0.15f, 0.15f);

    for (auto& step : seq.steps)
    {
        if (coin(rng_) < masterRate * pitchRate)
            step.pitch = randomPitch(scaleIndex, keyIndex, octaveRange);

        if (coin(rng_) < masterRate * gateRate)
            step.gate = !step.gate;

        if (coin(rng_) < masterRate * velRate) {
            int v = static_cast<int>(step.velocity) + velDelta(rng_);
            step.velocity = static_cast<uint8_t>(std::clamp(v, 1, 127));
        }

        if (coin(rng_) < masterRate * swingRate) {
            float sw = step.swingOffset + swingDelta(rng_);
            step.swingOffset = std::clamp(sw, -0.49f, 0.49f);
        }
    }
}
```

- [ ] **Step 3: Register in corrupt_SharedCode.vcxproj**

In the `<ItemGroup>` with ClCompile entries, add:
```xml
    <ClCompile Include="..\..\Source\engine\CorruptionEngine.cpp"/>
```
In the `<ItemGroup>` with ClInclude entries, add:
```xml
    <ClInclude Include="..\..\Source\engine\CorruptionEngine.h"/>
```

- [ ] **Step 4: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 5: Commit**

```bash
git add corrupt/Source/engine/ corrupt/Builds/
git commit -m "feat: add CorruptionEngine with probabilistic mutation"
```

---

## Task 5: APVTS Parameters + Corruption Wiring

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

Wire APVTS parameters for master corrupt + 4 sub-knobs. Fire corruption at end of each sequencer cycle.

- [ ] **Step 1: Add APVTS and CorruptionEngine to PluginProcessor.h**

Add these includes at the top (after existing includes):
```cpp
#include "engine/CorruptionEngine.h"
```

Add to private section of `CorruptAudioProcessor`:
```cpp
    CorruptionEngine corruptEngine_;

    // APVTS
    juce::AudioProcessorValueTreeState apvts_;
    static juce::AudioProcessorValueTreeState::ParameterLayout createParameterLayout();
```

Add to the existing private block, replacing or inserting before `JUCE_DECLARE_NON_COPYABLE`:
```cpp
    // Cycle tracking for corruption trigger
    int64_t cycleCountA_ = 0;
    int     prevStepA_   = -1;
    int     scaleIndex_  = 0;
    int     keyIndex_    = 0;
    int     octaveRange_ = 2;
```

Update the constructor initializer in .cpp to wire APVTS (next step).

- [ ] **Step 2: Add APVTS to PluginProcessor.cpp**

Replace the constructor and add parameter layout. Find the constructor and replace it:

```cpp
CorruptAudioProcessor::CorruptAudioProcessor()
#ifndef JucePlugin_PreferredChannelConfigurations
    : AudioProcessor(BusesProperties()),
#else
    :
#endif
      apvts_(*this, nullptr, "CORRUPT_PARAMS", createParameterLayout())
{
    seqA_.randomise(rng_, scaleIndex_, keyIndex_, octaveRange_);
}
```

Add the parameter layout function (before `prepareToPlay`):

```cpp
juce::AudioProcessorValueTreeState::ParameterLayout
CorruptAudioProcessor::createParameterLayout()
{
    std::vector<std::unique_ptr<juce::RangedAudioParameter>> params;

    auto pct = [](const juce::String& id, const juce::String& name, float def) {
        return std::make_unique<juce::AudioParameterFloat>(
            juce::ParameterID{id, 1}, name,
            juce::NormalisableRange<float>(0.0f, 1.0f), def);
    };

    params.push_back(pct("corrupt_master", "Corrupt",    0.0f));
    params.push_back(pct("corrupt_pitch",  "Pitch",      0.5f));
    params.push_back(pct("corrupt_gate",   "Gate",       0.3f));
    params.push_back(pct("corrupt_vel",    "Velocity",   0.5f));
    params.push_back(pct("corrupt_swing",  "Swing",      0.2f));

    return { params.begin(), params.end() };
}
```

- [ ] **Step 3: Fire corruption at end of cycle in processBlock**

In `processBlock`, inside the `if (stepNow != lastStepA_)` block, after calling `seqA_.advance()`, add the cycle-complete check:

```cpp
            // Check for cycle wrap (corruption trigger)
            int newStep = seqA_.currentStepIndex();
            if (prevStepA_ > newStep) // wrapped
            {
                float master = apvts_.getRawParameterValue("corrupt_master")->load();
                float pitch  = apvts_.getRawParameterValue("corrupt_pitch")->load();
                float gate   = apvts_.getRawParameterValue("corrupt_gate")->load();
                float vel    = apvts_.getRawParameterValue("corrupt_vel")->load();
                float swing  = apvts_.getRawParameterValue("corrupt_swing")->load();

                corruptEngine_.mutate(seqA_, master, pitch, gate, vel, swing,
                                      scaleIndex_, keyIndex_, octaveRange_);
            }
            prevStepA_ = newStep;
```

Also update `updateDisplayState()` to include masterCorrupt:
```cpp
    buf.masterCorrupt = apvts_.getRawParameterValue("corrupt_master")->load();
```

- [ ] **Step 4: Add 5 knobs to PluginEditor.h**

Add to private section of `CorruptAudioProcessorEditor`:
```cpp
    juce::Slider masterKnob_;
    juce::Slider pitchKnob_, gateKnob_, velKnob_, swingKnob_;

    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> masterAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> pitchAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> gateAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> velAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> swingAttach_;
```

- [ ] **Step 5: Wire knobs in PluginEditor.cpp**

In the constructor of `CorruptAudioProcessorEditor`, after `addAndMakeVisible(resetBtn_)`:

```cpp
    auto rotary = juce::Slider::RotaryHorizontalVerticalDrag;
    masterKnob_.setSliderStyle(rotary);
    masterKnob_.setTextBoxStyle(juce::Slider::TextBoxBelow, false, 60, 16);
    pitchKnob_.setSliderStyle(rotary);
    pitchKnob_.setTextBoxStyle(juce::Slider::TextBoxBelow, false, 60, 16);
    gateKnob_.setSliderStyle(rotary);
    gateKnob_.setTextBoxStyle(juce::Slider::TextBoxBelow, false, 60, 16);
    velKnob_.setSliderStyle(rotary);
    velKnob_.setTextBoxStyle(juce::Slider::TextBoxBelow, false, 60, 16);
    swingKnob_.setSliderStyle(rotary);
    swingKnob_.setTextBoxStyle(juce::Slider::TextBoxBelow, false, 60, 16);

    addAndMakeVisible(masterKnob_);
    addAndMakeVisible(pitchKnob_);
    addAndMakeVisible(gateKnob_);
    addAndMakeVisible(velKnob_);
    addAndMakeVisible(swingKnob_);

    auto& apvts = audioProcessor.apvts_;
    masterAttach_ = std::make_unique<juce::AudioProcessorValueTreeState::SliderAttachment>(apvts, "corrupt_master", masterKnob_);
    pitchAttach_  = std::make_unique<juce::AudioProcessorValueTreeState::SliderAttachment>(apvts, "corrupt_pitch",  pitchKnob_);
    gateAttach_   = std::make_unique<juce::AudioProcessorValueTreeState::SliderAttachment>(apvts, "corrupt_gate",   gateKnob_);
    velAttach_    = std::make_unique<juce::AudioProcessorValueTreeState::SliderAttachment>(apvts, "corrupt_vel",    velKnob_);
    swingAttach_  = std::make_unique<juce::AudioProcessorValueTreeState::SliderAttachment>(apvts, "corrupt_swing",  swingKnob_);
```

In `CorruptAudioProcessorEditor::resized()`, add knob layout after the reset button area:

```cpp
    // Corruption zone
    auto corruptRow = area.removeFromTop(120);
    masterKnob_.setBounds(corruptRow.removeFromLeft(100).reduced(4));
    auto subRow = corruptRow.removeFromLeft(280);
    int subW = subRow.getWidth() / 4;
    pitchKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    gateKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    velKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    swingKnob_.setBounds(subRow.reduced(4));
```

Also expose `apvts_` as public in PluginProcessor.h (change `private:` section):
```cpp
public:
    juce::AudioProcessorValueTreeState apvts_;
```
(Move the `apvts_` declaration to the public section.)

- [ ] **Step 6: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 7: Test in Ableton**

Press play, turn CORRUPT master to 100%, listen for mutations each cycle. Turn to 0%, pattern should lock. Set sub-knobs to 0 individually and verify only that parameter stops mutating.

- [ ] **Step 8: Commit**

```bash
git add corrupt/Source/
git commit -m "feat: sprint 2 complete — CorruptionEngine wired to APVTS, corruption fires per cycle"
```

---

## Task 6: Second Sequencer (Seq B)

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

Seq B is fully independent — separate playhead, separate length, separate corruption trigger.

- [ ] **Step 1: Extend DisplayState to include Seq B**

In `PluginProcessor.h`, replace the `DisplayState` struct:

```cpp
struct DisplayState {
    std::array<bool,    8> gatesA = {}, gatesB = {};
    std::array<uint8_t, 8> velA   = {}, velB   = {};
    int  playheadA  = 0, playheadB = 0;
    int  lenA       = 8, lenB      = 8;
    float masterCorrupt = 0.0f;
};
```

- [ ] **Step 2: Add Seq B members to PluginProcessor.h**

In the private section, add after `seqA_` declarations:

```cpp
    Sequencer seqB_;
    int64_t lastStepB_   = -1;
    uint8_t lastNoteB_   = 0;
    bool    noteBOn_     = false;
    int     prevStepB_   = -1;
```

Add public API:
```cpp
    void setSeqBLength(int len);
    void toggleStepB(int idx);
```

- [ ] **Step 3: Drive Seq B in processBlock and updateDisplayState**

In `CorruptAudioProcessor::CorruptAudioProcessor()`, add:
```cpp
    seqB_.randomise(rng_, scaleIndex_, keyIndex_, octaveRange_);
    seqB_.setLength(5); // default Seq B to 5 steps for immediate phasing
```

In `processBlock`, inside the sample loop after the Seq A block, add the identical pattern for Seq B:

```cpp
        // Seq B — same logic as Seq A
        if (stepNow != lastStepB_)
        {
            if (noteBOn_)
            {
                sendNoteOff(midiMessages, s, lastNoteB_, midiChannel_);
                noteBOn_ = false;
            }

            if (lastStepB_ != -1)
            {
                seqB_.advance();
                int newStepB = seqB_.currentStepIndex();
                if (prevStepB_ > newStepB)
                {
                    float master = apvts_.getRawParameterValue("corrupt_master")->load();
                    float pitch  = apvts_.getRawParameterValue("corrupt_pitch")->load();
                    float gate   = apvts_.getRawParameterValue("corrupt_gate")->load();
                    float vel    = apvts_.getRawParameterValue("corrupt_vel")->load();
                    float swing  = apvts_.getRawParameterValue("corrupt_swing")->load();
                    corruptEngine_.mutate(seqB_, master, pitch, gate, vel, swing,
                                          scaleIndex_, keyIndex_, octaveRange_);
                }
                prevStepB_ = newStepB;
            }
            lastStepB_ = stepNow;

            const Step& step = seqB_.currentStep();
            if (step.gate)
            {
                sendNoteOn(midiMessages, s, step.pitch, step.velocity, midiChannel_);
                lastNoteB_ = step.pitch;
                noteBOn_   = true;
            }
        }
```

In `updateDisplayState`, add Seq B fields:

```cpp
    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        buf.gatesB[i] = seqB_.steps[i].gate;
        buf.velB[i]   = seqB_.steps[i].velocity;
    }
    buf.playheadB = seqB_.currentStepIndex();
    buf.lenB      = seqB_.getLength();
```

Add implementations:
```cpp
void CorruptAudioProcessor::setSeqBLength(int len) { seqB_.setLength(len); }
void CorruptAudioProcessor::toggleStepB(int idx)    { seqB_.toggleGate(idx); }
```

Also update `resetPlayheads()`:
```cpp
void CorruptAudioProcessor::resetPlayheads()
{
    seqA_.reset(); lastStepA_ = -1; prevStepA_ = -1;
    seqB_.reset(); lastStepB_ = -1; prevStepB_ = -1;
}
```

- [ ] **Step 4: Add Seq B display to PluginEditor.h**

In `CorruptAudioProcessorEditor`, add:
```cpp
    SequencerDisplayComponent seqDisplayB_;
    juce::TextButton lenUpB_  { "+" };
    juce::TextButton lenDownB_{ "-" };
    juce::Label      lenLabelB_;
```

- [ ] **Step 5: Wire Seq B display in PluginEditor.cpp**

In the constructor, after seqDisplay_ wiring:
```cpp
    seqDisplayB_.onStepClicked = [this](int idx) {
        audioProcessor.toggleStepB(idx);
    };
    lenUpB_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqBLength(state.lenB + 1);
    };
    lenDownB_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqBLength(state.lenB - 1);
    };
    addAndMakeVisible(seqDisplayB_);
    addAndMakeVisible(lenUpB_);
    addAndMakeVisible(lenDownB_);
    addAndMakeVisible(lenLabelB_);
```

In `timerCallback`, add Seq B update:
```cpp
    seqDisplayB_.setDisplayState(state.gatesB, state.velB,
                                  state.playheadB, state.lenB);
    lenLabelB_.setText(juce::String(state.lenB), juce::dontSendNotification);
```

In `resized()`, add Seq B row directly after Seq A row:
```cpp
    // Seq B display
    auto seqRowB = area.removeFromTop(60);
    auto lenControlsB = seqRowB.removeFromRight(80);
    seqDisplayB_.setBounds(seqRowB.reduced(4));
    lenLabelB_.setBounds(lenControlsB.removeFromTop(20));
    lenUpB_.setBounds(lenControlsB.removeFromTop(20).reduced(2));
    lenDownB_.setBounds(lenControlsB.removeFromTop(20).reduced(2));
```

- [ ] **Step 6: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 7: Test in Ableton**

Set Seq A to 8 steps, Seq B to 5. Press play. Both rows should show independent playheads advancing at the same tempo, creating phasing. Both mutate independently.

- [ ] **Step 8: Commit**

```bash
git add corrupt/Source/
git commit -m "feat: add Seq B with independent playhead, length, and corruption trigger"
```

---

## Task 7: Scale Quantization System

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

Add QTZ toggle, 11 scale buttons, 12 key buttons, 4 octave range buttons. When QTZ is off, scaleIndex_ is forced to Chromatic (10) for mutations.

- [ ] **Step 1: Add scale/key state to PluginProcessor.h**

The `scaleIndex_`, `keyIndex_`, `octaveRange_` private members are already declared (Task 5). Add public setters:

```cpp
    void setScale(int scaleIndex);
    void setKey(int keyIndex);
    void setOctaveRange(int range);
    void setQuantize(bool on);

    int  getScaleIndex()  const { return scaleIndex_; }
    int  getKeyIndex()    const { return keyIndex_; }
    int  getOctaveRange() const { return octaveRange_; }
    bool getQuantize()    const { return quantize_; }
```

Add to private:
```cpp
    bool quantize_ = true;
```

- [ ] **Step 2: Implement setters in PluginProcessor.cpp**

```cpp
void CorruptAudioProcessor::setScale(int idx)      { scaleIndex_  = std::clamp(idx, 0, 10); }
void CorruptAudioProcessor::setKey(int idx)         { keyIndex_    = std::clamp(idx, 0, 11); }
void CorruptAudioProcessor::setOctaveRange(int r)   { octaveRange_ = std::clamp(r, 1, 4); }
void CorruptAudioProcessor::setQuantize(bool on)    { quantize_    = on; }
```

In the corruption mutate calls (Task 5, processBlock), change the `scaleIndex` arg:
```cpp
// Replace the two mutate() calls to use effective scale:
int effectiveScale = quantize_ ? scaleIndex_ : 10; // 10 = Chromatic
corruptEngine_.mutate(seqA_, master, pitch, gate, vel, swing,
                      effectiveScale, keyIndex_, octaveRange_);
// ... and for Seq B:
corruptEngine_.mutate(seqB_, master, pitch, gate, vel, swing,
                      effectiveScale, keyIndex_, octaveRange_);
```

- [ ] **Step 3: Add scale/key/octave controls to PluginEditor.h**

In `CorruptAudioProcessorEditor` private section, add:

```cpp
    // Scale controls
    static constexpr const char* SCALE_NAMES[] = {
        "MIN","MAJ","DOR","PHR","LYD","MIX","PNT","BLU","HRM","WHL","CHR"
    };
    static constexpr const char* KEY_NAMES[] = {
        "C","C#","D","Eb","E","F","F#","G","Ab","A","Bb","B"
    };

    juce::TextButton qtzBtn_{"QTZ"};
    std::array<juce::TextButton, 11> scaleBtns_;
    std::array<juce::TextButton, 12> keyBtns_;
    std::array<juce::TextButton, 4>  octaveBtns_;
```

- [ ] **Step 4: Wire controls in PluginEditor.cpp constructor**

After the knob setup code, add:

```cpp
    // QTZ
    qtzBtn_.setClickingTogglesState(true);
    qtzBtn_.setToggleState(true, juce::dontSendNotification);
    qtzBtn_.onClick = [this]() {
        audioProcessor.setQuantize(qtzBtn_.getToggleState());
    };
    addAndMakeVisible(qtzBtn_);

    // Scale buttons
    for (int i = 0; i < 11; ++i) {
        scaleBtns_[i].setButtonText(SCALE_NAMES[i]);
        scaleBtns_[i].onClick = [this, i]() {
            audioProcessor.setScale(i);
            for (auto& b : scaleBtns_) b.setToggleState(false, juce::dontSendNotification);
            scaleBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        scaleBtns_[i].setClickingTogglesState(false);
        if (i == 0) scaleBtns_[i].setToggleState(true, juce::dontSendNotification);
        addAndMakeVisible(scaleBtns_[i]);
    }

    // Key buttons
    for (int i = 0; i < 12; ++i) {
        keyBtns_[i].setButtonText(KEY_NAMES[i]);
        keyBtns_[i].onClick = [this, i]() {
            audioProcessor.setKey(i);
            for (auto& b : keyBtns_) b.setToggleState(false, juce::dontSendNotification);
            keyBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        keyBtns_[i].setClickingTogglesState(false);
        if (i == 0) keyBtns_[i].setToggleState(true, juce::dontSendNotification);
        addAndMakeVisible(keyBtns_[i]);
    }

    // Octave range buttons (1–4)
    for (int i = 0; i < 4; ++i) {
        octaveBtns_[i].setButtonText(juce::String(i + 1));
        octaveBtns_[i].onClick = [this, i]() {
            audioProcessor.setOctaveRange(i + 1);
            for (auto& b : octaveBtns_) b.setToggleState(false, juce::dontSendNotification);
            octaveBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        octaveBtns_[i].setClickingTogglesState(false);
        if (i == 1) octaveBtns_[i].setToggleState(true, juce::dontSendNotification); // default 2 oct
        addAndMakeVisible(octaveBtns_[i]);
    }
```

- [ ] **Step 5: Layout in PluginEditor.cpp resized()**

After the corruption zone, add a controls row:
```cpp
    // Controls row: QTZ + scales + keys + octave
    auto controlsRow = area.removeFromTop(32);
    qtzBtn_.setBounds(controlsRow.removeFromLeft(32).reduced(2));
    controlsRow.removeFromLeft(4);
    for (auto& b : scaleBtns_)
        b.setBounds(controlsRow.removeFromLeft(30).reduced(1));
    controlsRow.removeFromLeft(8);
    for (auto& b : keyBtns_)
        b.setBounds(controlsRow.removeFromLeft(24).reduced(1));
    controlsRow.removeFromLeft(8);
    for (auto& b : octaveBtns_)
        b.setBounds(controlsRow.removeFromLeft(20).reduced(1));
```

- [ ] **Step 6: Build and verify**

Build in VS2022. Expected: 0 errors.

- [ ] **Step 7: Test in Ableton**

Turn CORRUPT to 100%, select "Major" scale and key "A". Let it run. All mutated notes should stay in A Major. Toggle QTZ off — mutations should go fully chromatic.

- [ ] **Step 8: Commit**

```bash
git add corrupt/Source/
git commit -m "feat: scale quantization — 11 scales, 12 keys, 4 octave ranges, QTZ toggle"
```

---

## Task 8: Clock Division + MIDI Channel

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

- [ ] **Step 1: Add setters to PluginProcessor.h**

```cpp
    void setClockDivision(int idx); // 0=1/4, 1=1/8, 2=1/16, 3=1/32, 4=1/8T
    void setMidiChannel(int ch);    // 1–16
    int  getClockDivIndex() const { return clockDivIndex_; }
    int  getMidiChannel()   const { return midiChannel_; }
```

- [ ] **Step 2: Implement in PluginProcessor.cpp**

```cpp
void CorruptAudioProcessor::setClockDivision(int idx)
{
    clockDivIndex_ = std::clamp(idx, 0, 4);
    stepsPerBeat_  = clockDivToStepsPerBeat(clockDivIndex_);
    lastStepA_ = lastStepB_ = -1; // reset step tracking on division change
}

void CorruptAudioProcessor::setMidiChannel(int ch)
{
    midiChannel_ = std::clamp(ch, 1, 16);
}
```

- [ ] **Step 3: Add controls to PluginEditor.h**

```cpp
    static constexpr const char* CLOCK_NAMES[] = {"1/4","1/8","1/16","1/32","1/8T"};
    std::array<juce::TextButton, 5> clockBtns_;

    juce::TextButton  midiChDown_{"<"};
    juce::TextButton  midiChUp_{">"};
    juce::Label       midiChLabel_;
```

- [ ] **Step 4: Wire in PluginEditor.cpp constructor**

```cpp
    // Clock division
    for (int i = 0; i < 5; ++i) {
        clockBtns_[i].setButtonText(CLOCK_NAMES[i]);
        clockBtns_[i].onClick = [this, i]() {
            audioProcessor.setClockDivision(i);
            for (auto& b : clockBtns_) b.setToggleState(false, juce::dontSendNotification);
            clockBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        if (i == 2) clockBtns_[i].setToggleState(true, juce::dontSendNotification); // default 1/16
        addAndMakeVisible(clockBtns_[i]);
    }

    // MIDI channel
    midiChDown_.onClick = [this]() {
        int ch = audioProcessor.getMidiChannel() - 1;
        if (ch >= 1) {
            audioProcessor.setMidiChannel(ch);
            midiChLabel_.setText(juce::String(ch), juce::dontSendNotification);
        }
    };
    midiChUp_.onClick = [this]() {
        int ch = audioProcessor.getMidiChannel() + 1;
        if (ch <= 16) {
            audioProcessor.setMidiChannel(ch);
            midiChLabel_.setText(juce::String(ch), juce::dontSendNotification);
        }
    };
    midiChLabel_.setText("1", juce::dontSendNotification);
    midiChLabel_.setJustificationType(juce::Justification::centred);
    addAndMakeVisible(midiChDown_);
    addAndMakeVisible(midiChUp_);
    addAndMakeVisible(midiChLabel_);
```

- [ ] **Step 5: Layout in resized()**

After the controls row, add a clock row:
```cpp
    // Clock + MIDI channel row
    auto clockRow = area.removeFromTop(28);
    for (auto& b : clockBtns_)
        b.setBounds(clockRow.removeFromLeft(36).reduced(2));
    clockRow.removeFromLeft(20);
    midiChDown_.setBounds(clockRow.removeFromLeft(20).reduced(2));
    midiChLabel_.setBounds(clockRow.removeFromLeft(24));
    midiChUp_.setBounds(clockRow.removeFromLeft(20).reduced(2));
```

- [ ] **Step 6: Build, test, commit**

Build in VS2022. Test: change clock division while playing — step grid should advance at the new rate. Change MIDI channel — route both sequencers to the new channel.

```bash
git add corrupt/Source/
git commit -m "feat: sprint 3 complete — clock division, MIDI channel, scale quantization"
```

---

## Task 9: Buffer System

**Files:**
- Modify: `corrupt/Source/PluginProcessor.h`
- Modify: `corrupt/Source/PluginProcessor.cpp`
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

8 snapshot slots. Each stores full step data for both sequencers + lengths + scale/key.

- [ ] **Step 1: Define BufferSlot and add buffer members to PluginProcessor.h**

```cpp
struct BufferSlot {
    bool filled = false;
    std::array<Step, 8> stepsA, stepsB;
    int lenA = 8, lenB = 8;
    int scaleIndex = 0, keyIndex = 0, octaveRange = 2;
};
```

Add to PluginProcessor public section:
```cpp
    static constexpr int NUM_BUFFERS = 8;

    void saveBuffer(int slot);
    void recallBuffer(int slot);
    void clearBuffer(int slot);

    bool bufferFilled(int slot) const { return slots_[slot].filled; }
    int  activeBuffer()         const { return activeBuffer_; }
    void setActiveBuffer(int slot)    { activeBuffer_ = std::clamp(slot, 0, NUM_BUFFERS-1); }
```

Add to private:
```cpp
    std::array<BufferSlot, NUM_BUFFERS> slots_;
    int activeBuffer_ = 0;
```

- [ ] **Step 2: Implement buffer operations in PluginProcessor.cpp**

```cpp
void CorruptAudioProcessor::saveBuffer(int slot)
{
    slot = std::clamp(slot, 0, NUM_BUFFERS - 1);
    auto& s = slots_[slot];
    s.filled     = true;
    s.stepsA     = seqA_.steps;
    s.stepsB     = seqB_.steps;
    s.lenA       = seqA_.getLength();
    s.lenB       = seqB_.getLength();
    s.scaleIndex = scaleIndex_;
    s.keyIndex   = keyIndex_;
    s.octaveRange= octaveRange_;
}

void CorruptAudioProcessor::recallBuffer(int slot)
{
    slot = std::clamp(slot, 0, NUM_BUFFERS - 1);
    if (!slots_[slot].filled) return;

    const auto& s = slots_[slot];
    seqA_.steps = s.stepsA;
    seqB_.steps = s.stepsB;
    seqA_.setLength(s.lenA);
    seqB_.setLength(s.lenB);
    scaleIndex_  = s.scaleIndex;
    keyIndex_    = s.keyIndex;
    octaveRange_ = s.octaveRange;
}

void CorruptAudioProcessor::clearBuffer(int slot)
{
    slot = std::clamp(slot, 0, NUM_BUFFERS - 1);
    slots_[slot].filled = false;
}
```

- [ ] **Step 3: Add buffer UI to PluginEditor.h**

```cpp
    std::array<juce::TextButton, 8> bufferBtns_;
    juce::TextButton saveBtn_{"SAV"};
    juce::TextButton clearBtn_{"CLR"};
    juce::TextButton rstBtn2_{"RST"};   // the existing resetBtn_ can stay for playhead reset
```

- [ ] **Step 4: Wire buffer UI in PluginEditor.cpp constructor**

```cpp
    for (int i = 0; i < 8; ++i) {
        bufferBtns_[i].setButtonText(juce::String(i + 1));
        bufferBtns_[i].onClick = [this, i]() {
            // Single click: select (and recall if filled)
            audioProcessor.setActiveBuffer(i);
            if (audioProcessor.bufferFilled(i))
                audioProcessor.recallBuffer(i);
            for (auto& b : bufferBtns_)
                b.setToggleState(false, juce::dontSendNotification);
            bufferBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        bufferBtns_[i].setClickingTogglesState(false);
        addAndMakeVisible(bufferBtns_[i]);
    }
    bufferBtns_[0].setToggleState(true, juce::dontSendNotification);

    saveBtn_.onClick  = [this]() { audioProcessor.saveBuffer(audioProcessor.activeBuffer()); };
    clearBtn_.onClick = [this]() { audioProcessor.clearBuffer(audioProcessor.activeBuffer()); };

    addAndMakeVisible(saveBtn_);
    addAndMakeVisible(clearBtn_);
```

- [ ] **Step 5: Layout in resized()**

After clock row, add buffer bar:
```cpp
    auto bufferRow = area.removeFromTop(32);
    for (auto& b : bufferBtns_)
        b.setBounds(bufferRow.removeFromLeft(36).reduced(2));
    bufferRow.removeFromLeft(8);
    saveBtn_.setBounds(bufferRow.removeFromLeft(36).reduced(2));
    clearBtn_.setBounds(bufferRow.removeFromLeft(36).reduced(2));
```

- [ ] **Step 6: Build, test, commit**

Build in VS2022. Test: set up a pattern, press SAV on slot 1, corrupt until it sounds different, press slot 1 to recall — original pattern should return.

```bash
git add corrupt/Source/
git commit -m "feat: buffer system — 8 snapshot slots with save/recall/clear"
```

---

## Task 10: State Persistence

**Files:**
- Modify: `corrupt/Source/PluginProcessor.cpp`

Serialize all state to XML via ValueTree in `getStateInformation` / `setStateInformation`.

- [ ] **Step 1: Implement getStateInformation in PluginProcessor.cpp**

Replace the stub `getStateInformation`:

```cpp
void CorruptAudioProcessor::getStateInformation(juce::MemoryBlock& destData)
{
    juce::ValueTree state("CORRUPT_STATE");

    // APVTS params
    auto apvtsTree = apvts_.copyState();
    state.addChild(apvtsTree, -1, nullptr);

    // Sequencer A
    juce::ValueTree seqATree("SEQ_A");
    seqATree.setProperty("length", seqA_.getLength(), nullptr);
    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        juce::ValueTree stepTree("STEP");
        stepTree.setProperty("pitch",  seqA_.steps[i].pitch,       nullptr);
        stepTree.setProperty("gate",   seqA_.steps[i].gate ? 1 : 0, nullptr);
        stepTree.setProperty("vel",    seqA_.steps[i].velocity,     nullptr);
        stepTree.setProperty("swing",  seqA_.steps[i].swingOffset,  nullptr);
        seqATree.addChild(stepTree, -1, nullptr);
    }
    state.addChild(seqATree, -1, nullptr);

    // Sequencer B
    juce::ValueTree seqBTree("SEQ_B");
    seqBTree.setProperty("length", seqB_.getLength(), nullptr);
    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        juce::ValueTree stepTree("STEP");
        stepTree.setProperty("pitch",  seqB_.steps[i].pitch,       nullptr);
        stepTree.setProperty("gate",   seqB_.steps[i].gate ? 1 : 0, nullptr);
        stepTree.setProperty("vel",    seqB_.steps[i].velocity,     nullptr);
        stepTree.setProperty("swing",  seqB_.steps[i].swingOffset,  nullptr);
        seqBTree.addChild(stepTree, -1, nullptr);
    }
    state.addChild(seqBTree, -1, nullptr);

    // Settings
    juce::ValueTree settings("SETTINGS");
    settings.setProperty("scaleIndex",   scaleIndex_,   nullptr);
    settings.setProperty("keyIndex",     keyIndex_,     nullptr);
    settings.setProperty("octaveRange",  octaveRange_,  nullptr);
    settings.setProperty("clockDiv",     clockDivIndex_,nullptr);
    settings.setProperty("midiChannel",  midiChannel_,  nullptr);
    settings.setProperty("quantize",     quantize_ ? 1 : 0, nullptr);
    settings.setProperty("activeBuffer", activeBuffer_, nullptr);
    state.addChild(settings, -1, nullptr);

    // Buffers
    juce::ValueTree buffersTree("BUFFERS");
    for (int s = 0; s < NUM_BUFFERS; ++s) {
        juce::ValueTree slotTree("SLOT");
        slotTree.setProperty("filled", slots_[s].filled ? 1 : 0, nullptr);
        if (slots_[s].filled) {
            slotTree.setProperty("lenA",       slots_[s].lenA,       nullptr);
            slotTree.setProperty("lenB",       slots_[s].lenB,       nullptr);
            slotTree.setProperty("scaleIndex", slots_[s].scaleIndex, nullptr);
            slotTree.setProperty("keyIndex",   slots_[s].keyIndex,   nullptr);
            slotTree.setProperty("octaveRange",slots_[s].octaveRange,nullptr);
            auto writeSteps = [&](const std::array<Step,8>& steps, const juce::String& tag) {
                juce::ValueTree stepsTree(tag);
                for (auto& step : steps) {
                    juce::ValueTree st("STEP");
                    st.setProperty("pitch", step.pitch,            nullptr);
                    st.setProperty("gate",  step.gate ? 1 : 0,    nullptr);
                    st.setProperty("vel",   step.velocity,         nullptr);
                    st.setProperty("swing", step.swingOffset,      nullptr);
                    stepsTree.addChild(st, -1, nullptr);
                }
                slotTree.addChild(stepsTree, -1, nullptr);
            };
            writeSteps(slots_[s].stepsA, "STEPS_A");
            writeSteps(slots_[s].stepsB, "STEPS_B");
        }
        buffersTree.addChild(slotTree, -1, nullptr);
    }
    state.addChild(buffersTree, -1, nullptr);

    juce::MemoryOutputStream stream(destData, false);
    state.writeToStream(stream);
}
```

- [ ] **Step 2: Implement setStateInformation**

Replace the stub:

```cpp
void CorruptAudioProcessor::setStateInformation(const void* data, int sizeInBytes)
{
    juce::MemoryInputStream stream(data, static_cast<size_t>(sizeInBytes), false);
    auto state = juce::ValueTree::readFromStream(stream);
    if (!state.isValid()) return;

    // APVTS
    auto apvtsTree = state.getChildWithName(apvts_.state.getType());
    if (apvtsTree.isValid())
        apvts_.replaceState(apvtsTree);

    // Settings (load before seq restores)
    auto settings = state.getChildWithName("SETTINGS");
    if (settings.isValid()) {
        scaleIndex_    = settings.getProperty("scaleIndex",   0);
        keyIndex_      = settings.getProperty("keyIndex",     0);
        octaveRange_   = settings.getProperty("octaveRange",  2);
        clockDivIndex_ = settings.getProperty("clockDiv",     2);
        midiChannel_   = settings.getProperty("midiChannel",  1);
        quantize_      = (int)settings.getProperty("quantize", 1) != 0;
        activeBuffer_  = settings.getProperty("activeBuffer", 0);
        stepsPerBeat_  = clockDivToStepsPerBeat(clockDivIndex_);
    }

    auto readSeq = [](const juce::ValueTree& seqTree, Sequencer& seq) {
        if (!seqTree.isValid()) return;
        seq.setLength(seqTree.getProperty("length", 8));
        for (int i = 0; i < seqTree.getNumChildren() && i < Sequencer::MAX_STEPS; ++i) {
            auto st = seqTree.getChild(i);
            seq.steps[i].pitch       = (int)st.getProperty("pitch", 60);
            seq.steps[i].gate        = (int)st.getProperty("gate",  1) != 0;
            seq.steps[i].velocity    = (int)st.getProperty("vel",   100);
            seq.steps[i].swingOffset = (float)st.getProperty("swing", 0.0f);
        }
    };
    readSeq(state.getChildWithName("SEQ_A"), seqA_);
    readSeq(state.getChildWithName("SEQ_B"), seqB_);

    // Buffers
    auto buffersTree = state.getChildWithName("BUFFERS");
    if (buffersTree.isValid()) {
        for (int s = 0; s < NUM_BUFFERS && s < buffersTree.getNumChildren(); ++s) {
            auto slotTree = buffersTree.getChild(s);
            slots_[s].filled = (int)slotTree.getProperty("filled", 0) != 0;
            if (slots_[s].filled) {
                slots_[s].lenA       = slotTree.getProperty("lenA",       8);
                slots_[s].lenB       = slotTree.getProperty("lenB",       8);
                slots_[s].scaleIndex = slotTree.getProperty("scaleIndex", 0);
                slots_[s].keyIndex   = slotTree.getProperty("keyIndex",   0);
                slots_[s].octaveRange= slotTree.getProperty("octaveRange",2);
                auto readSteps = [&](std::array<Step,8>& steps, const juce::String& tag) {
                    auto stepsTree = slotTree.getChildWithName(tag);
                    if (!stepsTree.isValid()) return;
                    for (int i = 0; i < stepsTree.getNumChildren() && i < 8; ++i) {
                        auto st = stepsTree.getChild(i);
                        steps[i].pitch       = (int)st.getProperty("pitch", 60);
                        steps[i].gate        = (int)st.getProperty("gate",  1) != 0;
                        steps[i].velocity    = (int)st.getProperty("vel",   100);
                        steps[i].swingOffset = (float)st.getProperty("swing", 0.0f);
                    }
                };
                readSteps(slots_[s].stepsA, "STEPS_A");
                readSteps(slots_[s].stepsB, "STEPS_B");
            }
        }
    }
}
```

- [ ] **Step 3: Build, test, commit**

Build in VS2022. Test: set up a pattern + buffer slots, save the Ableton project, close and reopen — all state should restore exactly.

```bash
git add corrupt/Source/PluginProcessor.cpp
git commit -m "feat: sprint 4 complete — full state serialization via ValueTree"
```

---

## Task 11: CorruptLookAndFeel

**Files:**
- Create: `corrupt/Source/CorruptLookAndFeel.h`
- Create: `corrupt/Source/CorruptLookAndFeel.cpp`
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj`

- [ ] **Step 1: Create `corrupt/Source/CorruptLookAndFeel.h`**

```cpp
#pragma once
#include <JuceHeader.h>

class CorruptLookAndFeel : public juce::LookAndFeel_V4
{
public:
    // Color tokens (matching design spec)
    static constexpr juce::uint32 BG          = 0xFF0A0A0A;
    static constexpr juce::uint32 FG          = 0xFFE0E0E0;
    static constexpr juce::uint32 DIM         = 0xFF4A4A4A;
    static constexpr juce::uint32 ACCENT      = 0xFFFFFFFF;
    static constexpr juce::uint32 STEP_OFF    = 0xFF141414;
    static constexpr juce::uint32 STEP_BORDER = 0xFF2A2A2A;
    static constexpr juce::uint32 DANGER      = 0xFFE83030;

    CorruptLookAndFeel();

    void drawRotarySlider(juce::Graphics&, int x, int y, int width, int height,
                          float sliderPos, float startAngle, float endAngle,
                          juce::Slider&) override;

    void drawButtonBackground(juce::Graphics&, juce::Button&,
                              const juce::Colour& backgroundColour,
                              bool isHighlighted, bool isDown) override;

    void drawToggleButton(juce::Graphics&, juce::ToggleButton&,
                          bool isHighlighted, bool isDown) override;

    juce::Font getLabelFont(juce::Label&) override;
    juce::Font getTextButtonFont(juce::TextButton&, int buttonHeight) override;

    // Publicly accessible fonts (for editor paint methods)
    juce::Font displayFont;   // Martian Mono — loaded in Sprint 5 font task
    juce::Font bodyFont;      // DM Mono

private:
    void drawArcRing(juce::Graphics& g, float cx, float cy, float radius,
                     float startAngle, float endAngle, float value,
                     juce::Colour trackColour, juce::Colour fillColour,
                     float strokeWidth);
};
```

- [ ] **Step 2: Create `corrupt/Source/CorruptLookAndFeel.cpp`**

```cpp
#include "CorruptLookAndFeel.h"

CorruptLookAndFeel::CorruptLookAndFeel()
{
    // Use system monospace until fonts are embedded (Task 12)
    displayFont = juce::Font(juce::FontOptions("Courier New", 12.0f, juce::Font::bold));
    bodyFont    = juce::Font(juce::FontOptions("Courier New", 10.0f, juce::Font::plain));

    setColour(juce::ResizableWindow::backgroundColourId, juce::Colour(BG));
    setColour(juce::Slider::thumbColourId,               juce::Colour(ACCENT));
    setColour(juce::Slider::rotarySliderFillColourId,    juce::Colour(FG));
    setColour(juce::Slider::rotarySliderOutlineColourId, juce::Colour(DIM));
    setColour(juce::TextButton::buttonColourId,          juce::Colour(STEP_OFF));
    setColour(juce::TextButton::buttonOnColourId,        juce::Colour(ACCENT));
    setColour(juce::TextButton::textColourOffId,         juce::Colour(DIM));
    setColour(juce::TextButton::textColourOnId,          juce::Colour(BG));
    setColour(juce::Label::textColourId,                 juce::Colour(FG));
}

void CorruptLookAndFeel::drawArcRing(juce::Graphics& g,
                                      float cx, float cy, float radius,
                                      float startAngle, float endAngle,
                                      float value,
                                      juce::Colour trackColour,
                                      juce::Colour fillColour,
                                      float strokeWidth)
{
    // Track ring (full sweep)
    juce::Path track;
    track.addArc(cx - radius, cy - radius, radius * 2.0f, radius * 2.0f,
                 startAngle, endAngle, true);
    g.setColour(trackColour);
    g.strokePath(track, juce::PathStrokeType(strokeWidth,
                 juce::PathStrokeType::curved, juce::PathStrokeType::rounded));

    // Fill ring (value sweep)
    float valueAngle = startAngle + (endAngle - startAngle) * value;
    if (valueAngle > startAngle) {
        juce::Path fill;
        fill.addArc(cx - radius, cy - radius, radius * 2.0f, radius * 2.0f,
                    startAngle, valueAngle, true);
        g.setColour(fillColour);
        g.strokePath(fill, juce::PathStrokeType(strokeWidth,
                     juce::PathStrokeType::curved, juce::PathStrokeType::rounded));
    }
}

void CorruptLookAndFeel::drawRotarySlider(juce::Graphics& g,
                                           int x, int y, int width, int height,
                                           float sliderPos,
                                           float startAngle, float endAngle,
                                           juce::Slider& slider)
{
    juce::ignoreUnused(slider);

    float cx = x + width  * 0.5f;
    float cy = y + height * 0.5f;
    float minDim = std::min(width, height) * 0.45f;
    float outerR = minDim;
    float innerR = outerR - 4.0f;

    // Background circle
    g.setColour(juce::Colour(BG));
    g.fillEllipse(cx - innerR, cy - innerR, innerR * 2.0f, innerR * 2.0f);

    // Arc ring
    drawArcRing(g, cx, cy, outerR - 3.0f,
                startAngle, endAngle, sliderPos,
                juce::Colour(DIM), juce::Colour(FG), 3.0f);

    // Dot indicator
    float angle = startAngle + (endAngle - startAngle) * sliderPos - juce::MathConstants<float>::halfPi;
    float dotR  = innerR * 0.75f;
    float dotX  = cx + dotR * std::cos(angle);
    float dotY  = cy + dotR * std::sin(angle);
    g.setColour(juce::Colour(ACCENT));
    g.fillEllipse(dotX - 3.0f, dotY - 3.0f, 6.0f, 6.0f);
}

void CorruptLookAndFeel::drawButtonBackground(juce::Graphics& g,
                                               juce::Button& button,
                                               const juce::Colour&,
                                               bool isHighlighted, bool isDown)
{
    auto bounds = button.getLocalBounds().toFloat();
    bool active = button.getToggleState();

    juce::Colour fill = active   ? juce::Colour(ACCENT)    :
                        isDown   ? juce::Colour(0xFF3A3A3A) :
                        isHighlighted ? juce::Colour(0xFF222222) :
                        juce::Colour(STEP_OFF);

    juce::Colour border = isHighlighted ? juce::Colour(0xFF444444)
                                        : juce::Colour(STEP_BORDER);

    g.setColour(fill);
    g.fillRect(bounds);
    g.setColour(border);
    g.drawRect(bounds, 1.0f);
}

void CorruptLookAndFeel::drawToggleButton(juce::Graphics& g,
                                           juce::ToggleButton& button,
                                           bool isHighlighted, bool isDown)
{
    drawButtonBackground(g, button, {}, isHighlighted, isDown);

    bool active = button.getToggleState();
    g.setColour(active ? juce::Colour(BG) : juce::Colour(DIM));
    g.setFont(bodyFont.withHeight(9.0f));
    g.drawText(button.getButtonText(), button.getLocalBounds(),
               juce::Justification::centred);
}

juce::Font CorruptLookAndFeel::getLabelFont(juce::Label&)
{
    return bodyFont.withHeight(9.0f);
}

juce::Font CorruptLookAndFeel::getTextButtonFont(juce::TextButton&, int buttonHeight)
{
    return bodyFont.withHeight(std::min(9.0f, (float)buttonHeight * 0.6f));
}
```

- [ ] **Step 3: Register files in corrupt_SharedCode.vcxproj**

Add to ClCompile ItemGroup:
```xml
    <ClCompile Include="..\..\Source\CorruptLookAndFeel.cpp"/>
```
Add to ClInclude ItemGroup:
```xml
    <ClInclude Include="..\..\Source\CorruptLookAndFeel.h"/>
```

- [ ] **Step 4: Apply LookAndFeel in PluginEditor**

In `PluginEditor.h`, add member:
```cpp
    CorruptLookAndFeel laf_;
```

Add include to `PluginEditor.h`:
```cpp
#include "CorruptLookAndFeel.h"
```

In `CorruptAudioProcessorEditor` constructor (first line):
```cpp
    setLookAndFeel(&laf_);
```

In destructor:
```cpp
    setLookAndFeel(nullptr);
```

- [ ] **Step 5: Build and verify**

Build in VS2022. Expected: 0 errors. Plugin should now render with the monochrome flat style — dark background, arc knobs, flat buttons with white fill when active.

- [ ] **Step 6: Commit**

```bash
git add corrupt/Source/CorruptLookAndFeel.h corrupt/Source/CorruptLookAndFeel.cpp corrupt/Builds/ corrupt/Source/PluginEditor.h corrupt/Source/PluginEditor.cpp
git commit -m "feat: CorruptLookAndFeel — monochrome arc knobs, flat buttons, color tokens"
```

---

## Task 12: Font Embedding (Martian Mono + DM Mono)

**Files:**
- Add: `corrupt/Assets/MartianMono-Bold.ttf`
- Add: `corrupt/Assets/DMM-Regular.ttf`
- Modify: `corrupt/corrupt.jucer` (add to Resources group)
- Modify: `corrupt/Builds/VisualStudio2022/corrupt_SharedCode.vcxproj` (add BinaryData.cpp)
- Modify: `corrupt/Source/CorruptLookAndFeel.cpp`

> **Prerequisite:** Download Martian Mono and DM Mono TTFs from Google Fonts (both OFL licensed).
> - Martian Mono: https://fonts.google.com/specimen/Martian+Mono → download, extract `MartianMono-ExtraBold.ttf`
> - DM Mono: https://fonts.google.com/specimen/DM+Mono → download, extract `DMMono-Regular.ttf`

- [ ] **Step 1: Place font files**

Create folder `corrupt/Assets/` and place both TTFs there:
```
corrupt/Assets/MartianMono-ExtraBold.ttf
corrupt/Assets/DMMono-Regular.ttf
```

- [ ] **Step 2: Add fonts to corrupt.jucer**

Open `corrupt/corrupt.jucer` in a text editor. Find the `<MAINGROUP>` element. Inside the `<GROUP id=... name="Source">` block, add a new Resources group:

```xml
      <GROUP id="AssetsGrp" name="Assets">
        <FILE id="MartianMono1" name="MartianMono-ExtraBold.ttf" compile="0" resource="1"
              file="Assets/MartianMono-ExtraBold.ttf"/>
        <FILE id="DMMono1" name="DMMono-Regular.ttf" compile="0" resource="1"
              file="Assets/DMMono-Regular.ttf"/>
      </GROUP>
```

After editing the .jucer, open it in **Projucer** and do **File → Save Project and Open in IDE**. This regenerates the BinaryData.h/.cpp files in `JuceLibraryCode/`.

If Projucer is not available, manually create `corrupt/JuceLibraryCode/BinaryData.h` and `BinaryData.cpp` using JUCE's binary resource tool or by following the auto-generated format. The Projucer approach is strongly preferred.

- [ ] **Step 3: Add BinaryData.cpp to vcxproj**

After Projucer regenerates, the file will be at `corrupt/JuceLibraryCode/BinaryData.cpp`. In `corrupt_SharedCode.vcxproj`, add to ClCompile:
```xml
    <ClCompile Include="..\..\JuceLibraryCode\BinaryData.cpp"/>
```

- [ ] **Step 4: Load fonts in CorruptLookAndFeel constructor**

Replace the placeholder font lines in `CorruptLookAndFeel.cpp`:

```cpp
    // Load embedded fonts from BinaryData
    {
        int dataSize = 0;
        const char* data = BinaryData::getNamedResource("MartianMono_ExtraBold_ttf", dataSize);
        if (data && dataSize > 0) {
            juce::Typeface::Ptr tf = juce::Typeface::createSystemTypefaceFor(data, dataSize);
            displayFont = juce::Font(tf).withHeight(12.0f);
        } else {
            displayFont = juce::Font(juce::FontOptions("Courier New", 12.0f, juce::Font::bold));
        }
    }
    {
        int dataSize = 0;
        const char* data = BinaryData::getNamedResource("DMMono_Regular_ttf", dataSize);
        if (data && dataSize > 0) {
            juce::Typeface::Ptr tf = juce::Typeface::createSystemTypefaceFor(data, dataSize);
            bodyFont = juce::Font(tf).withHeight(10.0f);
        } else {
            bodyFont = juce::Font(juce::FontOptions("Courier New", 10.0f, juce::Font::plain));
        }
    }
```

Add `#include "../JuceLibraryCode/BinaryData.h"` at the top of `CorruptLookAndFeel.cpp`.

- [ ] **Step 5: Update PluginEditor paint() to use display font for header**

In `CorruptAudioProcessorEditor::paint()`, replace the plain `g.setFont(20.0f)` call:

```cpp
    g.setFont(laf_.displayFont.withHeight(24.0f));
    // Set letter spacing via AttributedString for the CORRUPT title
    juce::AttributedString title;
    title.setJustification(juce::Justification::centred);
    title.append("CORRUPT", laf_.displayFont.withHeight(24.0f).boldened(),
                 juce::Colour(FG));
    auto headerBounds = getLocalBounds().removeFromTop(50).toFloat();
    title.draw(g, headerBounds);
```

- [ ] **Step 6: Build, verify, commit**

Build in VS2022. Expected: 0 errors. Plugin title should now render in Martian Mono.

```bash
git add corrupt/Assets/ corrupt/JuceLibraryCode/ corrupt/corrupt.jucer corrupt/Builds/ corrupt/Source/CorruptLookAndFeel.cpp corrupt/Source/PluginEditor.cpp
git commit -m "feat: embed Martian Mono and DM Mono fonts via BinaryData"
```

---

## Task 13: Visual Effects — Grain, Noise, Header Glitch

**Files:**
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`

Three visual effects per the design spec:
1. **Grain overlay** — static low-opacity noise on the plugin surface, pre-generated once
2. **Step noise** — fractal noise over step cells, alpha proportional to master corrupt value
3. **Header glitch** — RGB-split animation above 60% corrupt, driven by a separate timer

- [ ] **Step 1: Add visual effect members to PluginEditor.h**

Add to private section of `CorruptAudioProcessorEditor`:

```cpp
    juce::Image grainTexture_;      // generated once at startup
    juce::Image stepNoiseTexture_;  // generated once, tiled over steps
    float lastMasterCorrupt_ = 0.0f;

    // Glitch animation state
    bool  glitchActive_  = false;
    int   glitchOffsetR_ = 0, glitchOffsetC_ = 0;
    juce::Random random_;

    void generateGrainTexture();
    void generateStepNoiseTexture();
```

- [ ] **Step 2: Implement texture generation in PluginEditor.cpp**

Add these methods:

```cpp
void CorruptAudioProcessorEditor::generateGrainTexture()
{
    int w = getWidth(), h = getHeight();
    grainTexture_ = juce::Image(juce::Image::ARGB, w, h, true);
    juce::Image::BitmapData pixels(grainTexture_, juce::Image::BitmapData::writeOnly);
    juce::Random rng(42);

    for (int y = 0; y < h; ++y) {
        for (int x = 0; x < w; ++x) {
            uint8_t v = static_cast<uint8_t>(rng.nextInt(256));
            uint8_t a = static_cast<uint8_t>(rng.nextInt(30) + 5); // 5–35 alpha
            pixels.setPixelColour(x, y, juce::Colour(v, v, v, a));
        }
    }
}

void CorruptAudioProcessorEditor::generateStepNoiseTexture()
{
    // Small tile (64x64) tiled over step cells
    int w = 64, h = 64;
    stepNoiseTexture_ = juce::Image(juce::Image::ARGB, w, h, true);
    juce::Image::BitmapData pixels(stepNoiseTexture_, juce::Image::BitmapData::writeOnly);
    juce::Random rng(99);

    for (int y = 0; y < h; ++y) {
        for (int x = 0; x < w; ++x) {
            uint8_t v = static_cast<uint8_t>(rng.nextInt(256));
            pixels.setPixelColour(x, y, juce::Colour(v, v, v, (uint8_t)255));
        }
    }
}
```

Call both in the constructor after `setSize(720, 460)`:
```cpp
    generateGrainTexture();
    generateStepNoiseTexture();
```

- [ ] **Step 3: Draw grain overlay in paint()**

In `CorruptAudioProcessorEditor::paint()`, after `g.fillAll` (first line), add:

```cpp
    // Grain overlay — always visible at low opacity
    if (grainTexture_.isValid()) {
        g.setOpacity(0.06f);
        g.drawImage(grainTexture_, getLocalBounds().toFloat());
        g.setOpacity(1.0f);
    }
```

- [ ] **Step 4: Draw step noise in SequencerDisplayComponent::paint()**

In `SequencerDisplayComponent::paint()`, after drawing all cells, add:

```cpp
    // Caller sets this before setDisplayState
    if (noiseAlpha_ > 0.01f && noiseTexture_ != nullptr && noiseTexture_->isValid()) {
        juce::Rectangle<int> all(0, 0, getWidth(), getHeight());
        g.setOpacity(noiseAlpha_);
        // tile the texture
        for (int tx = 0; tx < getWidth(); tx += noiseTexture_->getWidth()) {
            for (int ty = 0; ty < getHeight(); ty += noiseTexture_->getHeight()) {
                g.drawImage(*noiseTexture_, tx, ty,
                            noiseTexture_->getWidth(), noiseTexture_->getHeight(),
                            0, 0, noiseTexture_->getWidth(), noiseTexture_->getHeight());
            }
        }
        g.setOpacity(1.0f);
    }
```

Add to `SequencerDisplayComponent` private section:
```cpp
    float noiseAlpha_          = 0.0f;
    const juce::Image* noiseTexture_ = nullptr;
```

Add public setter:
```cpp
    void setNoiseAlpha(float alpha, const juce::Image* texture) {
        noiseAlpha_   = alpha;
        noiseTexture_ = texture;
        repaint();
    }
```

In `timerCallback()`, update noise on both displays:
```cpp
    float corrupt = state.masterCorrupt;
    seqDisplay_.setNoiseAlpha(corrupt, &stepNoiseTexture_);
    seqDisplayB_.setNoiseAlpha(corrupt, &stepNoiseTexture_);
    lastMasterCorrupt_ = corrupt;
```

- [ ] **Step 5: Header glitch animation**

In `paint()`, after drawing "CORRUPT" title, add:

```cpp
    // Header glitch — above 60% corrupt
    if (lastMasterCorrupt_ > 0.6f) {
        float intensity = (lastMasterCorrupt_ - 0.6f) / 0.4f;
        int offsetR = random_.nextInt(6) - 3;
        int offsetC = random_.nextInt(6) - 3;

        // Red channel shadow
        g.setColour(juce::Colour(255, 0, 0, (uint8_t)(30 * intensity)));
        g.setFont(laf_.displayFont.withHeight(24.0f));
        g.drawText("CORRUPT",
                   getLocalBounds().removeFromTop(50).translated(offsetR, 0),
                   juce::Justification::centred);

        // Cyan channel shadow
        g.setColour(juce::Colour(0, 255, 255, (uint8_t)(25 * intensity)));
        g.drawText("CORRUPT",
                   getLocalBounds().removeFromTop(50).translated(-offsetC, 0),
                   juce::Justification::centred);
    }
```

The 30fps timer already drives repaints; glitch offsets update each tick from `random_`.

- [ ] **Step 6: Build, test, commit**

Build in VS2022. Test: plugin surface should have subtle grain. Slowly raise CORRUPT — step cells should get increasingly noisy. Above 60%, header should start flickering with colored shadows.

```bash
git add corrupt/Source/PluginEditor.h corrupt/Source/PluginEditor.cpp
git commit -m "feat: visual effects — grain overlay, step noise proportional to corrupt, header glitch"
```

---

## Task 14: Animations, Polish + Final Layout

**Files:**
- Modify: `corrupt/Source/PluginEditor.h`
- Modify: `corrupt/Source/PluginEditor.cpp`
- Modify: `corrupt/Source/CorruptLookAndFeel.h`
- Modify: `corrupt/Source/CorruptLookAndFeel.cpp`

Sprint 5 completion: staggered section fade-in on load, velocity bars already implemented in Step display (Task 3), steps-beyond-length dimming (already in Step display), and footer.

- [ ] **Step 1: Staggered section fade-in**

Add to `PluginEditor.h` private section:
```cpp
    std::array<float, 6> sectionAlpha_ = {0,0,0,0,0,0}; // one per section
    bool  fadeComplete_ = false;
    int   fadeTickCount_ = 0;
```

In `timerCallback()`, add fade-in logic at the top:
```cpp
    // Staggered fade-in: each section fades up at 40ms intervals
    // At 30fps, 40ms ≈ 1.2 ticks, so we advance one section per 1–2 ticks
    if (!fadeComplete_) {
        fadeTickCount_++;
        for (int i = 0; i < 6; ++i) {
            int startTick = i * 2; // 2 ticks ≈ 67ms between sections
            if (fadeTickCount_ >= startTick)
                sectionAlpha_[i] = std::min(1.0f, sectionAlpha_[i] + 0.15f);
        }
        if (sectionAlpha_[5] >= 1.0f) fadeComplete_ = true;
        repaint();
    }
```

In `paint()`, apply section alphas by drawing each section into a sub-image or just setting opacity before painting each sub-rect. Simplest approach — draw each horizontal section at its alpha:

```cpp
    // Section labels drawn at their alpha
    auto drawSection = [&](const juce::Rectangle<int>& bounds,
                           const juce::String& label, float alpha) {
        g.setOpacity(alpha);
        g.setColour(juce::Colour(0xFF4A4A4A));
        g.setFont(laf_.displayFont.withHeight(7.0f));
        g.drawText(label, bounds.removeFromLeft(60).removeFromTop(12),
                   juce::Justification::centredLeft);
        g.setOpacity(1.0f);
    };
```

Use this in the sections layout (header, Seq A, Seq B, Corruption, Controls, Buffer).

- [ ] **Step 2: Add footer**

In `PluginEditor.h`, add:
```cpp
    juce::Label footerLabel_;
```

In constructor:
```cpp
    footerLabel_.setText("VST3  |  MIDI CH: 1  |  v0.1.0", juce::dontSendNotification);
    footerLabel_.setFont(laf_.bodyFont.withHeight(8.0f));
    footerLabel_.setColour(juce::Label::textColourId, juce::Colour(0xFF4A4A4A));
    footerLabel_.setJustificationType(juce::Justification::centredRight);
    addAndMakeVisible(footerLabel_);
```

In `resized()`, add at the end:
```cpp
    auto footer = getLocalBounds().removeFromBottom(20);
    footerLabel_.setBounds(footer.reduced(8, 0));
```

In `timerCallback()`, update MIDI channel in footer:
```cpp
    footerLabel_.setText(
        "VST3  |  CH " + juce::String(audioProcessor.getMidiChannel()) + "  |  v0.1.0",
        juce::dontSendNotification);
```

- [ ] **Step 3: Full layout pass — match mockup proportions**

The plugin is 720×460px. Adjust `resized()` to use the full viewport with these heights:

```
Header:           50px
Seq A row:        60px
Seq B row:        60px
Corruption zone: 120px
Controls row:     32px
Clock row:        28px
Buffer bar:       36px
Footer:           20px
─────────────────
Total:           406px  (54px remaining = padding between sections)
```

Update `resized()` to add `area.removeFromTop(8)` spacers between sections and ensure all controls fit within their rows.

- [ ] **Step 4: Section label improvements in paint()**

Replace the `g.drawText("CORRUPT", ...)` header paint with a full header section using Martian Mono:

```cpp
    // Plugin title
    auto headerArea = getLocalBounds().removeFromTop(50);
    g.setOpacity(sectionAlpha_[0]);
    g.setColour(juce::Colour(0xFFE0E0E0));
    g.setFont(laf_.displayFont.withHeight(24.0f).boldened());
    g.drawText("CORRUPT", headerArea, juce::Justification::centred);

    g.setColour(juce::Colour(0xFF4A4A4A));
    g.setFont(laf_.bodyFont.withHeight(8.0f));
    g.drawText("SHIFT REGISTER MIDI SEQ",
               headerArea.translated(0, 16), juce::Justification::centred);
    g.setOpacity(1.0f);
```

- [ ] **Step 5: Build final and test all success criteria**

Build in VS2022. Load in Ableton. Verify each success criterion from the spec:

1. Press play → hear an evolving sequence from both sequencers
2. CORRUPT 0%→100% → smooth progression from locked to chaotic
3. Hear a good pattern, turn CORRUPT to 0% → locks immediately
4. Save to buffer slot, corrupt further, recall → original pattern returns
5. Seq A=8 steps, Seq B=5 steps → phasing patterns emerge
6. Change scale/key → mutations sound harmonically coherent
7. Step display accurately tracks playhead, clicking steps toggles gates

- [ ] **Step 6: Final commit**

```bash
git add corrupt/Source/
git commit -m "feat: sprint 5 complete — full visual design, animations, polish, all success criteria met"
```

---

## Spec Coverage Check

| Spec Requirement | Task |
|---|---|
| Sequencer step data (pitch/gate/vel/swing) | Task 1 |
| Sample-accurate step advancement | Task 2 |
| MIDI note-on/note-off output | Task 2 |
| Bit Flip (click to toggle gate) | Task 3 |
| LEN +/- controls | Task 3 |
| Reset playheads | Task 3 |
| CorruptionEngine `effective_rate = master × sub` | Task 4 |
| APVTS parameters (5 knobs) | Task 5 |
| Corruption fires at end of each sequencer cycle | Task 5 |
| Seq B independent playhead + length | Task 6 |
| Scale quantization (11 scales, 12 keys, 4 octave ranges) | Task 7 |
| QTZ toggle | Task 7 |
| Clock division (1/4, 1/8, 1/16, 1/32, 1/8T) | Task 8 |
| MIDI channel selector (1–16) | Task 8 |
| Buffer system (8 slots, save/recall/clear) | Task 9 |
| State persistence (getStateInformation / setStateInformation) | Task 10 |
| CorruptLookAndFeel (arc knobs, flat buttons, color tokens) | Task 11 |
| Martian Mono + DM Mono embedded fonts | Task 12 |
| Grain overlay + step noise + header glitch | Task 13 |
| Staggered fade-in animation | Task 14 |
| Velocity bars on steps | Task 3 |
| Steps-beyond-length dimmed to 20% | Task 3 |
| Footer (format badge, MIDI channel, version) | Task 14 |

**Out of scope (confirmed):** Bit Shift, Chain Seq, play direction options, per-seq MIDI channel, preset browser, undo/redo, MIDI input, standalone mode.
