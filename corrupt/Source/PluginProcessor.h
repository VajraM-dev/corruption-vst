#pragma once
#include <JuceHeader.h>
#include "engine/Sequencer.h"
#include "engine/CorruptionEngine.h"

struct BufferSlot {
    bool filled = false;
    std::array<Step, 8> stepsA, stepsB;
    int lenA = 8, lenB = 8;
    int scaleIndex = 0, keyIndex = 0, octaveRange = 2;
};

struct DisplayState {
    std::array<bool,    8> gatesA = {}, gatesB = {};
    std::array<uint8_t, 8> velA   = {}, velB   = {};
    int  playheadA  = 0, playheadB = 0;
    int  lenA       = 8, lenB      = 8;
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

    // APVTS — public so editor can attach sliders
    juce::AudioProcessorValueTreeState apvts_;

    // Seq A controls
    void setSeqALength(int len);
    void toggleStepA(int idx);

    // Seq B controls
    void setSeqBLength(int len);
    void toggleStepB(int idx);

    // Global controls
    void resetPlayheads();
    void setClockDivision(int idx); // 0=1/4, 1=1/8, 2=1/16, 3=1/32, 4=1/8T
    void setMidiChannel(int ch);    // 1-16
    void setScale(int scaleIndex);
    void setKey(int keyIndex);
    void setOctaveRange(int range);
    void setQuantize(bool on);

    int  getClockDivIndex() const { return clockDivIndex_; }
    int  getMidiChannel()   const { return midiChannel_; }
    int  getScaleIndex()    const { return scaleIndex_; }
    int  getKeyIndex()      const { return keyIndex_; }
    int  getOctaveRange()   const { return octaveRange_; }
    bool getQuantize()      const { return quantize_; }

    // Buffer system
    static constexpr int NUM_BUFFERS = 8;
    void saveBuffer(int slot);
    void recallBuffer(int slot);
    void clearBuffer(int slot);
    bool bufferFilled(int slot) const { return slots_[slot].filled; }
    int  activeBuffer()         const { return activeBuffer_; }
    void setActiveBuffer(int slot)    { activeBuffer_ = std::clamp(slot, 0, NUM_BUFFERS - 1); }

private:
    Sequencer seqA_, seqB_;
    CorruptionEngine corruptEngine_;
    std::mt19937 rng_{ std::random_device{}() };

    double sampleRate_ = 44100.0;

    // Clock tracking
    int    midiChannel_     = 1;
    int    clockDivIndex_   = 2;    // default 1/16
    double stepsPerBeat_    = 4.0;

    // Seq A tracking
    int64_t lastStepA_   = -1;
    uint8_t lastNoteA_   = 0;
    bool    noteAOn_     = false;
    int     prevStepA_   = -1;

    // Seq B tracking
    int64_t lastStepB_   = -1;
    uint8_t lastNoteB_   = 0;
    bool    noteBOn_     = false;
    int     prevStepB_   = -1;

    // Scale/key state
    int  scaleIndex_  = 0;
    int  keyIndex_    = 0;
    int  octaveRange_ = 2;
    bool quantize_    = true;

    // Cycle tracking for corruption trigger
    int64_t cycleCountA_ = 0;

    // Buffer system
    std::array<BufferSlot, NUM_BUFFERS> slots_;
    int activeBuffer_ = 0;

    // Display double-buffer
    DisplayState displayBuf_[2];
    std::atomic<int> displayReadIdx_{ 0 };

    void updateDisplayState();
    void sendNoteOff(juce::MidiBuffer& midi, int sampleOffset, uint8_t note, int channel);
    void sendNoteOn(juce::MidiBuffer& midi, int sampleOffset, uint8_t note, uint8_t vel, int channel);

    static double clockDivToStepsPerBeat(int idx);
    static juce::AudioProcessorValueTreeState::ParameterLayout createParameterLayout();

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(CorruptAudioProcessor)
};
