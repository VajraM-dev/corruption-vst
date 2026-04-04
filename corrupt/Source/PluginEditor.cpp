#include "PluginProcessor.h"
#include "PluginEditor.h"

CorruptAudioProcessorEditor::CorruptAudioProcessorEditor(CorruptAudioProcessor& p)
    : AudioProcessorEditor(&p), audioProcessor(p)
{
    setLookAndFeel(&laf_);
    setSize(720, 460);

    generateGrainTexture();
    generateStepNoiseTexture();

    //==========================================================================
    // Seq A
    seqDisplay_.onStepClicked = [this](int idx) {
        audioProcessor.toggleStepA(idx);
    };
    lenUpA_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqALength(state.lenA + 1);
    };
    lenDownA_.onClick = [this]() {
        auto state = audioProcessor.getDisplayState();
        audioProcessor.setSeqALength(state.lenA - 1);
    };
    lenLabelA_.setJustificationType(juce::Justification::centred);

    addAndMakeVisible(seqDisplay_);
    addAndMakeVisible(lenUpA_);
    addAndMakeVisible(lenDownA_);
    addAndMakeVisible(lenLabelA_);

    //==========================================================================
    // Seq B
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
    lenLabelB_.setJustificationType(juce::Justification::centred);

    addAndMakeVisible(seqDisplayB_);
    addAndMakeVisible(lenUpB_);
    addAndMakeVisible(lenDownB_);
    addAndMakeVisible(lenLabelB_);

    //==========================================================================
    // Reset
    resetBtn_.onClick = [this]() { audioProcessor.resetPlayheads(); };
    addAndMakeVisible(resetBtn_);

    //==========================================================================
    // Corruption knobs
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

    //==========================================================================
    // QTZ button
    qtzBtn_.setClickingTogglesState(true);
    qtzBtn_.setToggleState(true, juce::dontSendNotification);
    qtzBtn_.onClick = [this]() {
        audioProcessor.setQuantize(qtzBtn_.getToggleState());
    };
    addAndMakeVisible(qtzBtn_);

    // Scale buttons
    for (int i = 0; i < 11; ++i) {
        scaleBtns_[i].setButtonText(SCALE_NAMES[i]);
        scaleBtns_[i].setClickingTogglesState(false);
        if (i == 0) scaleBtns_[i].setToggleState(true, juce::dontSendNotification);
        scaleBtns_[i].onClick = [this, i]() {
            audioProcessor.setScale(i);
            for (auto& b : scaleBtns_) b.setToggleState(false, juce::dontSendNotification);
            scaleBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        addAndMakeVisible(scaleBtns_[i]);
    }

    // Key buttons
    for (int i = 0; i < 12; ++i) {
        keyBtns_[i].setButtonText(KEY_NAMES[i]);
        keyBtns_[i].setClickingTogglesState(false);
        if (i == 0) keyBtns_[i].setToggleState(true, juce::dontSendNotification);
        keyBtns_[i].onClick = [this, i]() {
            audioProcessor.setKey(i);
            for (auto& b : keyBtns_) b.setToggleState(false, juce::dontSendNotification);
            keyBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        addAndMakeVisible(keyBtns_[i]);
    }

    // Octave range buttons (1-4)
    for (int i = 0; i < 4; ++i) {
        octaveBtns_[i].setButtonText(juce::String(i + 1));
        octaveBtns_[i].setClickingTogglesState(false);
        if (i == 1) octaveBtns_[i].setToggleState(true, juce::dontSendNotification); // default 2 oct
        octaveBtns_[i].onClick = [this, i]() {
            audioProcessor.setOctaveRange(i + 1);
            for (auto& b : octaveBtns_) b.setToggleState(false, juce::dontSendNotification);
            octaveBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        addAndMakeVisible(octaveBtns_[i]);
    }

    //==========================================================================
    // Clock division buttons
    for (int i = 0; i < 5; ++i) {
        clockBtns_[i].setButtonText(CLOCK_NAMES[i]);
        clockBtns_[i].setClickingTogglesState(false);
        if (i == 2) clockBtns_[i].setToggleState(true, juce::dontSendNotification); // default 1/16
        clockBtns_[i].onClick = [this, i]() {
            audioProcessor.setClockDivision(i);
            for (auto& b : clockBtns_) b.setToggleState(false, juce::dontSendNotification);
            clockBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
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

    //==========================================================================
    // Buffer buttons
    for (int i = 0; i < 8; ++i) {
        bufferBtns_[i].setButtonText(juce::String(i + 1));
        bufferBtns_[i].setClickingTogglesState(false);
        if (i == 0) bufferBtns_[i].setToggleState(true, juce::dontSendNotification);
        bufferBtns_[i].onClick = [this, i]() {
            audioProcessor.setActiveBuffer(i);
            if (audioProcessor.bufferFilled(i))
                audioProcessor.recallBuffer(i);
            for (auto& b : bufferBtns_) b.setToggleState(false, juce::dontSendNotification);
            bufferBtns_[i].setToggleState(true, juce::dontSendNotification);
        };
        addAndMakeVisible(bufferBtns_[i]);
    }

    saveBtn_.onClick  = [this]() { audioProcessor.saveBuffer(audioProcessor.activeBuffer()); };
    clearBtn_.onClick = [this]() { audioProcessor.clearBuffer(audioProcessor.activeBuffer()); };
    addAndMakeVisible(saveBtn_);
    addAndMakeVisible(clearBtn_);

    //==========================================================================
    // Footer
    footerLabel_.setText("VST3  |  CH 1  |  v0.1.0", juce::dontSendNotification);
    footerLabel_.setFont(laf_.bodyFont.withHeight(8.0f));
    footerLabel_.setColour(juce::Label::textColourId, juce::Colour(0xFF4A4A4A));
    footerLabel_.setJustificationType(juce::Justification::centredRight);
    addAndMakeVisible(footerLabel_);

    startTimerHz(30);
}

CorruptAudioProcessorEditor::~CorruptAudioProcessorEditor()
{
    stopTimer();
    setLookAndFeel(nullptr);
}

//==============================================================================
void CorruptAudioProcessorEditor::timerCallback()
{
    // Staggered fade-in
    if (!fadeComplete_) {
        fadeTickCount_++;
        for (int i = 0; i < 6; ++i) {
            int startTick = i * 2;
            if (fadeTickCount_ >= startTick)
                sectionAlpha_[i] = std::min(1.0f, sectionAlpha_[i] + 0.15f);
        }
        if (sectionAlpha_[5] >= 1.0f) fadeComplete_ = true;
        repaint();
    }

    auto state = audioProcessor.getDisplayState();

    seqDisplay_.setDisplayState(state.gatesA, state.velA, state.playheadA, state.lenA);
    seqDisplayB_.setDisplayState(state.gatesB, state.velB, state.playheadB, state.lenB);

    float corrupt = state.masterCorrupt;
    seqDisplay_.setNoiseAlpha(corrupt * 0.35f, &stepNoiseTexture_);
    seqDisplayB_.setNoiseAlpha(corrupt * 0.35f, &stepNoiseTexture_);
    lastMasterCorrupt_ = corrupt;

    lenLabelA_.setText(juce::String(state.lenA), juce::dontSendNotification);
    lenLabelB_.setText(juce::String(state.lenB), juce::dontSendNotification);

    footerLabel_.setText(
        "VST3  |  CH " + juce::String(audioProcessor.getMidiChannel()) + "  |  v0.1.0",
        juce::dontSendNotification);
}

//==============================================================================
void CorruptAudioProcessorEditor::paint(juce::Graphics& g)
{
    g.fillAll(juce::Colour(CorruptLookAndFeel::BG));

    // Grain overlay
    if (grainTexture_.isValid()) {
        g.setOpacity(0.06f);
        g.drawImage(grainTexture_, getLocalBounds().toFloat());
        g.setOpacity(1.0f);
    }

    // Header
    auto headerArea = getLocalBounds().removeFromTop(50);
    g.setOpacity(sectionAlpha_[0]);
    g.setColour(juce::Colour(CorruptLookAndFeel::FG));
    g.setFont(laf_.displayFont.withHeight(24.0f));
    g.drawText("CORRUPT", headerArea, juce::Justification::centred);

    g.setColour(juce::Colour(CorruptLookAndFeel::DIM));
    g.setFont(laf_.bodyFont.withHeight(8.0f));
    g.drawText("SHIFT REGISTER MIDI SEQ",
               headerArea.translated(0, 16), juce::Justification::centred);
    g.setOpacity(1.0f);

    // Header glitch — above 60% corrupt
    if (lastMasterCorrupt_ > 0.6f) {
        float intensity = (lastMasterCorrupt_ - 0.6f) / 0.4f;
        int offsetR = random_.nextInt(6) - 3;
        int offsetC = random_.nextInt(6) - 3;

        g.setColour(juce::Colour((uint8_t)255, (uint8_t)0, (uint8_t)0, (uint8_t)(30 * intensity)));
        g.setFont(laf_.displayFont.withHeight(24.0f));
        g.drawText("CORRUPT",
                   getLocalBounds().removeFromTop(50).translated(offsetR, 0),
                   juce::Justification::centred);

        g.setColour(juce::Colour((uint8_t)0, (uint8_t)255, (uint8_t)255, (uint8_t)(25 * intensity)));
        g.drawText("CORRUPT",
                   getLocalBounds().removeFromTop(50).translated(-offsetC, 0),
                   juce::Justification::centred);
    }

    // Section labels
    auto area = getLocalBounds();
    area.removeFromTop(50); // header

    g.setOpacity(sectionAlpha_[1]);
    g.setColour(juce::Colour(CorruptLookAndFeel::DIM));
    g.setFont(laf_.bodyFont.withHeight(7.0f));
    g.drawText("SEQ A", area.removeFromTop(4).withHeight(10).translated(4, 0),
               juce::Justification::centredLeft);
    g.setOpacity(1.0f);
}

//==============================================================================
void CorruptAudioProcessorEditor::resized()
{
    auto area = getLocalBounds();

    // Header: 50px
    area.removeFromTop(50);

    // Footer at the bottom
    footerLabel_.setBounds(area.removeFromBottom(20).reduced(8, 0));

    // Seq A row: 60px
    auto seqRowA = area.removeFromTop(60);
    auto lenControlsA = seqRowA.removeFromRight(80);
    seqDisplay_.setBounds(seqRowA.reduced(4));
    lenLabelA_.setBounds(lenControlsA.removeFromTop(20));
    lenUpA_.setBounds(lenControlsA.removeFromTop(20).reduced(2));
    lenDownA_.setBounds(lenControlsA.removeFromTop(20).reduced(2));

    area.removeFromTop(4); // spacer

    // Seq B row: 60px
    auto seqRowB = area.removeFromTop(60);
    auto lenControlsB = seqRowB.removeFromRight(80);
    seqDisplayB_.setBounds(seqRowB.reduced(4));
    lenLabelB_.setBounds(lenControlsB.removeFromTop(20));
    lenUpB_.setBounds(lenControlsB.removeFromTop(20).reduced(2));
    lenDownB_.setBounds(lenControlsB.removeFromTop(20).reduced(2));

    area.removeFromTop(4); // spacer

    // RST button
    resetBtn_.setBounds(area.removeFromTop(24).removeFromLeft(60).translated(8, 0));

    area.removeFromTop(4); // spacer

    // Corruption zone: 120px
    auto corruptRow = area.removeFromTop(120);
    masterKnob_.setBounds(corruptRow.removeFromLeft(100).reduced(4));
    auto subRow = corruptRow.removeFromLeft(280);
    int subW = subRow.getWidth() / 4;
    pitchKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    gateKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    velKnob_.setBounds(subRow.removeFromLeft(subW).reduced(4));
    swingKnob_.setBounds(subRow.reduced(4));

    area.removeFromTop(4); // spacer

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

    area.removeFromTop(4); // spacer

    // Clock + MIDI channel row
    auto clockRow = area.removeFromTop(28);
    for (auto& b : clockBtns_)
        b.setBounds(clockRow.removeFromLeft(36).reduced(2));
    clockRow.removeFromLeft(20);
    midiChDown_.setBounds(clockRow.removeFromLeft(20).reduced(2));
    midiChLabel_.setBounds(clockRow.removeFromLeft(24));
    midiChUp_.setBounds(clockRow.removeFromLeft(20).reduced(2));

    area.removeFromTop(4); // spacer

    // Buffer bar
    auto bufferRow = area.removeFromTop(32);
    for (auto& b : bufferBtns_)
        b.setBounds(bufferRow.removeFromLeft(36).reduced(2));
    bufferRow.removeFromLeft(8);
    saveBtn_.setBounds(bufferRow.removeFromLeft(36).reduced(2));
    clearBtn_.setBounds(bufferRow.removeFromLeft(36).reduced(2));
}

//==============================================================================
void CorruptAudioProcessorEditor::generateGrainTexture()
{
    int w = getWidth(), h = getHeight();
    grainTexture_ = juce::Image(juce::Image::ARGB, w, h, true);
    juce::Image::BitmapData pixels(grainTexture_, juce::Image::BitmapData::writeOnly);
    juce::Random rng(42);

    for (int y = 0; y < h; ++y) {
        for (int x = 0; x < w; ++x) {
            uint8_t v = static_cast<uint8_t>(rng.nextInt(256));
            uint8_t a = static_cast<uint8_t>(rng.nextInt(30) + 5);
            pixels.setPixelColour(x, y, juce::Colour(v, v, v, a));
        }
    }
}

void CorruptAudioProcessorEditor::generateStepNoiseTexture()
{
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
