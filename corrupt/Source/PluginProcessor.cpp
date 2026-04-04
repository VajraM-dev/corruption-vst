#include "PluginProcessor.h"
#include "PluginEditor.h"
#include <cmath>

CorruptAudioProcessor::CorruptAudioProcessor()
#ifndef JucePlugin_PreferredChannelConfigurations
    : AudioProcessor(BusesProperties()
                     .withOutput("Output", juce::AudioChannelSet::stereo(), true)),
#else
    :
#endif
      apvts_(*this, nullptr, "CORRUPT_PARAMS", createParameterLayout())
{
    seqA_.randomise(rng_, scaleIndex_, keyIndex_, octaveRange_);
    seqB_.randomise(rng_, scaleIndex_, keyIndex_, octaveRange_);
    seqB_.setLength(5); // default Seq B to 5 steps for immediate phasing
}

CorruptAudioProcessor::~CorruptAudioProcessor() {}

//==============================================================================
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

//==============================================================================
const juce::String CorruptAudioProcessor::getName() const { return JucePlugin_Name; }
bool CorruptAudioProcessor::acceptsMidi()  const { return true; }
bool CorruptAudioProcessor::producesMidi() const { return true; }
bool CorruptAudioProcessor::isMidiEffect() const { return false; }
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
    lastStepB_      = -1;
    noteAOn_        = false;
    noteBOn_        = false;
}

void CorruptAudioProcessor::releaseResources() {}

#ifndef JucePlugin_PreferredChannelConfigurations
bool CorruptAudioProcessor::isBusesLayoutSupported(const BusesLayout& layouts) const
{
    // Accept stereo or disabled output; pass-through audio otherwise untouched
    const auto& out = layouts.getMainOutputChannelSet();
    return out == juce::AudioChannelSet::stereo()
        || out == juce::AudioChannelSet::mono()
        || out.isDisabled();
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

        // --- Seq A ---
        if (stepNow != lastStepA_)
        {
            if (noteAOn_)
            {
                sendNoteOff(midiMessages, s, lastNoteA_, midiChannel_);
                noteAOn_ = false;
            }

            if (lastStepA_ != -1)
            {
                seqA_.advance();

                int newStep = seqA_.currentStepIndex();
                if (prevStepA_ > newStep) // wrapped — end of cycle
                {
                    float master = apvts_.getRawParameterValue("corrupt_master")->load();
                    float pitch  = apvts_.getRawParameterValue("corrupt_pitch")->load();
                    float gate   = apvts_.getRawParameterValue("corrupt_gate")->load();
                    float vel    = apvts_.getRawParameterValue("corrupt_vel")->load();
                    float swing  = apvts_.getRawParameterValue("corrupt_swing")->load();
                    int effectiveScale = quantize_ ? scaleIndex_ : 10;
                    corruptEngine_.mutate(seqA_, master, pitch, gate, vel, swing,
                                          effectiveScale, keyIndex_, octaveRange_);
                }
                prevStepA_ = newStep;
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

        // --- Seq B ---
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
                if (prevStepB_ > newStepB) // wrapped
                {
                    float master = apvts_.getRawParameterValue("corrupt_master")->load();
                    float pitch  = apvts_.getRawParameterValue("corrupt_pitch")->load();
                    float gate   = apvts_.getRawParameterValue("corrupt_gate")->load();
                    float vel    = apvts_.getRawParameterValue("corrupt_vel")->load();
                    float swing  = apvts_.getRawParameterValue("corrupt_swing")->load();
                    int effectiveScale = quantize_ ? scaleIndex_ : 10;
                    corruptEngine_.mutate(seqB_, master, pitch, gate, vel, swing,
                                          effectiveScale, keyIndex_, octaveRange_);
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
        buf.gatesB[i] = seqB_.steps[i].gate;
        buf.velB[i]   = seqB_.steps[i].velocity;
    }
    buf.playheadA     = seqA_.currentStepIndex();
    buf.lenA          = seqA_.getLength();
    buf.playheadB     = seqB_.currentStepIndex();
    buf.lenB          = seqB_.getLength();
    buf.masterCorrupt = apvts_.getRawParameterValue("corrupt_master")->load();

    displayReadIdx_.store(writeIdx);
}

DisplayState CorruptAudioProcessor::getDisplayState() const
{
    return displayBuf_[displayReadIdx_.load()];
}

//==============================================================================
void CorruptAudioProcessor::setSeqALength(int len) { seqA_.setLength(len); }
void CorruptAudioProcessor::toggleStepA(int idx)    { seqA_.toggleGate(idx); }
void CorruptAudioProcessor::setSeqBLength(int len) { seqB_.setLength(len); }
void CorruptAudioProcessor::toggleStepB(int idx)    { seqB_.toggleGate(idx); }

void CorruptAudioProcessor::resetPlayheads()
{
    seqA_.reset(); lastStepA_ = -1; prevStepA_ = -1;
    seqB_.reset(); lastStepB_ = -1; prevStepB_ = -1;
}

void CorruptAudioProcessor::setClockDivision(int idx)
{
    clockDivIndex_ = std::clamp(idx, 0, 4);
    stepsPerBeat_  = clockDivToStepsPerBeat(clockDivIndex_);
    lastStepA_ = lastStepB_ = -1;
}

void CorruptAudioProcessor::setMidiChannel(int ch)   { midiChannel_  = std::clamp(ch, 1, 16); }
void CorruptAudioProcessor::setScale(int idx)         { scaleIndex_   = std::clamp(idx, 0, 10); }
void CorruptAudioProcessor::setKey(int idx)           { keyIndex_     = std::clamp(idx, 0, 11); }
void CorruptAudioProcessor::setOctaveRange(int r)     { octaveRange_  = std::clamp(r, 1, 4); }
void CorruptAudioProcessor::setQuantize(bool on)      { quantize_     = on; }

//==============================================================================
void CorruptAudioProcessor::saveBuffer(int slot)
{
    slot = std::clamp(slot, 0, NUM_BUFFERS - 1);
    auto& s = slots_[slot];
    s.filled      = true;
    s.stepsA      = seqA_.steps;
    s.stepsB      = seqB_.steps;
    s.lenA        = seqA_.getLength();
    s.lenB        = seqB_.getLength();
    s.scaleIndex  = scaleIndex_;
    s.keyIndex    = keyIndex_;
    s.octaveRange = octaveRange_;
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

//==============================================================================
void CorruptAudioProcessor::getStateInformation(juce::MemoryBlock& destData)
{
    juce::ValueTree state("CORRUPT_STATE");

    auto apvtsTree = apvts_.copyState();
    state.addChild(apvtsTree, -1, nullptr);

    juce::ValueTree seqATree("SEQ_A");
    seqATree.setProperty("length", seqA_.getLength(), nullptr);
    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        juce::ValueTree stepTree("STEP");
        stepTree.setProperty("pitch",  seqA_.steps[i].pitch,            nullptr);
        stepTree.setProperty("gate",   seqA_.steps[i].gate ? 1 : 0,     nullptr);
        stepTree.setProperty("vel",    seqA_.steps[i].velocity,          nullptr);
        stepTree.setProperty("swing",  seqA_.steps[i].swingOffset,       nullptr);
        seqATree.addChild(stepTree, -1, nullptr);
    }
    state.addChild(seqATree, -1, nullptr);

    juce::ValueTree seqBTree("SEQ_B");
    seqBTree.setProperty("length", seqB_.getLength(), nullptr);
    for (int i = 0; i < Sequencer::MAX_STEPS; ++i) {
        juce::ValueTree stepTree("STEP");
        stepTree.setProperty("pitch",  seqB_.steps[i].pitch,            nullptr);
        stepTree.setProperty("gate",   seqB_.steps[i].gate ? 1 : 0,     nullptr);
        stepTree.setProperty("vel",    seqB_.steps[i].velocity,          nullptr);
        stepTree.setProperty("swing",  seqB_.steps[i].swingOffset,       nullptr);
        seqBTree.addChild(stepTree, -1, nullptr);
    }
    state.addChild(seqBTree, -1, nullptr);

    juce::ValueTree settings("SETTINGS");
    settings.setProperty("scaleIndex",   scaleIndex_,       nullptr);
    settings.setProperty("keyIndex",     keyIndex_,         nullptr);
    settings.setProperty("octaveRange",  octaveRange_,      nullptr);
    settings.setProperty("clockDiv",     clockDivIndex_,    nullptr);
    settings.setProperty("midiChannel",  midiChannel_,      nullptr);
    settings.setProperty("quantize",     quantize_ ? 1 : 0, nullptr);
    settings.setProperty("activeBuffer", activeBuffer_,     nullptr);
    state.addChild(settings, -1, nullptr);

    juce::ValueTree buffersTree("BUFFERS");
    for (int s = 0; s < NUM_BUFFERS; ++s) {
        juce::ValueTree slotTree("SLOT");
        slotTree.setProperty("filled", slots_[s].filled ? 1 : 0, nullptr);
        if (slots_[s].filled) {
            slotTree.setProperty("lenA",        slots_[s].lenA,        nullptr);
            slotTree.setProperty("lenB",        slots_[s].lenB,        nullptr);
            slotTree.setProperty("scaleIndex",  slots_[s].scaleIndex,  nullptr);
            slotTree.setProperty("keyIndex",    slots_[s].keyIndex,    nullptr);
            slotTree.setProperty("octaveRange", slots_[s].octaveRange, nullptr);
            auto writeSteps = [&](const std::array<Step,8>& steps, const juce::String& tag) {
                juce::ValueTree stepsTree(tag);
                for (auto& step : steps) {
                    juce::ValueTree st("STEP");
                    st.setProperty("pitch", step.pitch,          nullptr);
                    st.setProperty("gate",  step.gate ? 1 : 0,  nullptr);
                    st.setProperty("vel",   step.velocity,       nullptr);
                    st.setProperty("swing", step.swingOffset,    nullptr);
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

void CorruptAudioProcessor::setStateInformation(const void* data, int sizeInBytes)
{
    juce::MemoryInputStream stream(data, static_cast<size_t>(sizeInBytes), false);
    auto state = juce::ValueTree::readFromStream(stream);
    if (!state.isValid()) return;

    auto apvtsTree = state.getChildWithName(apvts_.state.getType());
    if (apvtsTree.isValid())
        apvts_.replaceState(apvtsTree);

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

    auto buffersTree = state.getChildWithName("BUFFERS");
    if (buffersTree.isValid()) {
        for (int s = 0; s < NUM_BUFFERS && s < buffersTree.getNumChildren(); ++s) {
            auto slotTree = buffersTree.getChild(s);
            slots_[s].filled = (int)slotTree.getProperty("filled", 0) != 0;
            if (slots_[s].filled) {
                slots_[s].lenA        = slotTree.getProperty("lenA",        8);
                slots_[s].lenB        = slotTree.getProperty("lenB",        8);
                slots_[s].scaleIndex  = slotTree.getProperty("scaleIndex",  0);
                slots_[s].keyIndex    = slotTree.getProperty("keyIndex",    0);
                slots_[s].octaveRange = slotTree.getProperty("octaveRange", 2);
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

//==============================================================================
bool CorruptAudioProcessor::hasEditor() const { return true; }
juce::AudioProcessorEditor* CorruptAudioProcessor::createEditor()
{
    return new CorruptAudioProcessorEditor(*this);
}

//==============================================================================
juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    return new CorruptAudioProcessor();
}
