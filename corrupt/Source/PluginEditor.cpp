#include "PluginProcessor.h"
#include "PluginEditor.h"

CorruptAudioProcessorEditor::CorruptAudioProcessorEditor(CorruptAudioProcessor& p)
    : AudioProcessorEditor(&p), audioProcessor(p)
{
    setLookAndFeel(&laf_);
    setSize(820, 530);

    generateGrainTexture();
    generateStepNoiseTexture();

    //==========================================================================
    // Seq A
    seqDisplay_.onStepClicked = [this](int idx) { audioProcessor.toggleStepA(idx); };
    lenUpA_.onClick = [this]() {
        audioProcessor.setSeqALength(audioProcessor.getDisplayState().lenA + 1);
    };
    lenDownA_.onClick = [this]() {
        audioProcessor.setSeqALength(audioProcessor.getDisplayState().lenA - 1);
    };
    lenLabelA_.setJustificationType(juce::Justification::centred);
    lenLabelA_.setColour(juce::Label::textColourId, juce::Colour(CorruptLookAndFeel::FG));
    lenLabelA_.setFont(laf_.displayFont.withHeight(14.0f));
    addAndMakeVisible(seqDisplay_);
    addAndMakeVisible(lenUpA_);
    addAndMakeVisible(lenDownA_);
    addAndMakeVisible(lenLabelA_);

    //==========================================================================
    // Seq B
    seqDisplayB_.onStepClicked = [this](int idx) { audioProcessor.toggleStepB(idx); };
    lenUpB_.onClick = [this]() {
        audioProcessor.setSeqBLength(audioProcessor.getDisplayState().lenB + 1);
    };
    lenDownB_.onClick = [this]() {
        audioProcessor.setSeqBLength(audioProcessor.getDisplayState().lenB - 1);
    };
    lenLabelB_.setJustificationType(juce::Justification::centred);
    lenLabelB_.setColour(juce::Label::textColourId, juce::Colour(CorruptLookAndFeel::FG));
    lenLabelB_.setFont(laf_.displayFont.withHeight(14.0f));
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
    auto pctText = [](double v) { return juce::String(juce::roundToInt(v * 100)) + "%"; };
    auto setupKnob = [&](juce::Slider& k, int textW, int textH) {
        k.setSliderStyle(juce::Slider::RotaryHorizontalVerticalDrag);
        k.setTextBoxStyle(juce::Slider::TextBoxBelow, false, textW, textH);
        k.textFromValueFunction = pctText;
    };
    setupKnob(masterKnob_, 72, 16);
    setupKnob(pitchKnob_,  56, 14);
    setupKnob(gateKnob_,   56, 14);
    setupKnob(velKnob_,    56, 14);
    setupKnob(swingKnob_,  56, 14);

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
    qtzBtn_.onClick = [this]() { audioProcessor.setQuantize(qtzBtn_.getToggleState()); };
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
        if (i == 1) octaveBtns_[i].setToggleState(true, juce::dontSendNotification);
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
        if (i == 2) clockBtns_[i].setToggleState(true, juce::dontSendNotification);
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
        if (ch >= 1) audioProcessor.setMidiChannel(ch);
    };
    midiChUp_.onClick = [this]() {
        int ch = audioProcessor.getMidiChannel() + 1;
        if (ch <= 16) audioProcessor.setMidiChannel(ch);
    };
    midiChLabel_.setText("1", juce::dontSendNotification);
    midiChLabel_.setJustificationType(juce::Justification::centred);
    midiChLabel_.setColour(juce::Label::textColourId, juce::Colour(CorruptLookAndFeel::FG));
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
    // Footer labels
    footerLeft_.setText("VST3", juce::dontSendNotification);
    footerLeft_.setFont(laf_.bodyFont.withHeight(9.0f));
    footerLeft_.setColour(juce::Label::textColourId, juce::Colour(0xFF303030));
    footerLeft_.setJustificationType(juce::Justification::centredLeft);
    addAndMakeVisible(footerLeft_);

    footerRight_.setText("v0.1.0", juce::dontSendNotification);
    footerRight_.setFont(laf_.bodyFont.withHeight(9.0f));
    footerRight_.setColour(juce::Label::textColourId, juce::Colour(0xFF303030));
    footerRight_.setJustificationType(juce::Justification::centredRight);
    addAndMakeVisible(footerRight_);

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
    if (!fadeComplete_) {
        fadeTickCount_++;
        for (int i = 0; i < 6; ++i) {
            if (fadeTickCount_ >= i * 2)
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
    midiChLabel_.setText(juce::String(audioProcessor.getMidiChannel()), juce::dontSendNotification);
}

//==============================================================================
// Layout constants — 820 x 530
static constexpr int PW = 820;   // plugin width
static constexpr int PH = 530;   // plugin height
static constexpr int PD = 20;    // padding

// Section Y boundaries
static constexpr int Y_HDR   = 56;    // header bottom
static constexpr int Y_SEQ   = 200;   // sequencer bottom (144px)
static constexpr int Y_COR   = 346;   // corruption bottom (146px)
static constexpr int Y_CTL   = 404;   // controls bottom (58px)
static constexpr int Y_BUF   = 450;   // buffer bottom (46px)
// footer: 450..530 (80px — compact)

void CorruptAudioProcessorEditor::paint(juce::Graphics& g)
{
    const int W = getWidth();
    auto border = juce::Colour(0xFF1E1E1E);
    auto dim    = juce::Colour(CorruptLookAndFeel::DIM);

    g.fillAll(juce::Colour(CorruptLookAndFeel::BG));

    // Grain overlay
    if (grainTexture_.isValid()) {
        g.setOpacity(0.06f);
        g.drawImage(grainTexture_, getLocalBounds().toFloat());
        g.setOpacity(1.0f);
    }

    // ── HEADER ──
    g.setOpacity(sectionAlpha_[0]);
    g.setColour(juce::Colour(CorruptLookAndFeel::ACCENT));
    g.setFont(laf_.displayFont.withHeight(26.0f));
    g.drawText("CORRUPT", PD, 14, 280, 32, juce::Justification::centredLeft);
    g.setColour(dim);
    g.setFont(laf_.bodyFont.withHeight(10.0f));
    g.drawText("Shift Register MIDI Seq", W - PD - 220, 24, 220, 16, juce::Justification::centredRight);
    g.setOpacity(1.0f);

    // Header glitch
    if (lastMasterCorrupt_ > 0.6f) {
        float intensity = (lastMasterCorrupt_ - 0.6f) / 0.4f;
        int oR = random_.nextInt(6) - 3, oC = random_.nextInt(6) - 3;
        g.setFont(laf_.displayFont.withHeight(26.0f));
        g.setColour(juce::Colour((uint8_t)255, (uint8_t)0, (uint8_t)0, (uint8_t)(30 * intensity)));
        g.drawText("CORRUPT", PD + oR, 14, 280, 32, juce::Justification::centredLeft);
        g.setColour(juce::Colour((uint8_t)0, (uint8_t)255, (uint8_t)255, (uint8_t)(25 * intensity)));
        g.drawText("CORRUPT", PD - oC, 14, 280, 32, juce::Justification::centredLeft);
    }

    // ── SECTION BORDERS ──
    auto hline = [&](int y) { g.setColour(border); g.fillRect(0, y, W, 1); };
    hline(Y_HDR);
    hline(Y_SEQ);
    hline(Y_COR);
    hline(Y_CTL);
    hline(Y_BUF);

    // ── SEQUENCER LABELS ──
    g.setOpacity(sectionAlpha_[1]);
    g.setColour(dim);
    g.setFont(laf_.displayFont.withHeight(9.0f));
    g.drawText("SEQ A", PD, Y_HDR + 18, 40, 12, juce::Justification::centredLeft);
    g.drawText("SEQ B", PD, Y_HDR + 86, 40, 12, juce::Justification::centredLeft);

    // LEN labels below -/+ buttons
    g.setFont(laf_.bodyFont.withHeight(7.0f));
    g.drawText("LEN", W - PD - 60, Y_HDR + 62, 60, 10, juce::Justification::centred);
    g.drawText("LEN", W - PD - 60, Y_HDR + 130, 60, 10, juce::Justification::centred);
    g.setOpacity(1.0f);

    // ── CORRUPTION LABELS ──
    g.setOpacity(sectionAlpha_[2]);
    g.setColour(dim);
    g.setFont(laf_.displayFont.withHeight(10.0f));
    g.drawText("CORRUPT", PD, Y_SEQ + 8, 110, 14, juce::Justification::centred);

    // Sub-knob labels
    g.setFont(laf_.bodyFont.withHeight(9.0f));
    int sx = 150, sw = 80;
    g.drawText("Pitch", sx,        Y_COR - 18, sw, 14, juce::Justification::centred);
    g.drawText("Gate",  sx + sw,   Y_COR - 18, sw, 14, juce::Justification::centred);
    g.drawText("Vel",   sx + sw*2, Y_COR - 18, sw, 14, juce::Justification::centred);
    g.drawText("Swing", sx + sw*3, Y_COR - 18, sw, 14, juce::Justification::centred);

    // Oct divider + label
    int octDiv = W - 86;
    g.setColour(border);
    g.fillRect(octDiv, Y_SEQ + 8, 1, Y_COR - Y_SEQ - 16);
    g.setColour(dim);
    g.setFont(laf_.displayFont.withHeight(8.0f));
    g.drawText("OCT", octDiv + 8, Y_SEQ + 8, 56, 12, juce::Justification::centredLeft);
    g.setOpacity(1.0f);

    // ── CONTROLS ROW LABELS + DIVIDERS ──
    // Calculate x positions matching resized()
    int scaleGroupEnd = PD + 34 + 11 * 30;  // QTZ + 11 scale btns
    int div1x = scaleGroupEnd + 8;
    int keyGroupStart = div1x + 10;
    int keyGroupEnd = keyGroupStart + 12 * 22;
    int div2x = keyGroupEnd + 8;
    int clockStart = div2x + 10;

    g.setOpacity(sectionAlpha_[3]);
    g.setColour(dim);
    g.setFont(laf_.displayFont.withHeight(8.0f));
    g.drawText("SCALE", PD, Y_COR + 4, 42, 12, juce::Justification::centredLeft);
    g.drawText("KEY",   keyGroupStart, Y_COR + 4, 30, 12, juce::Justification::centredLeft);
    g.drawText("CLOCK", clockStart, Y_COR + 4, 42, 12, juce::Justification::centredLeft);

    g.setColour(border);
    g.fillRect(div1x, Y_COR + 2, 1, Y_CTL - Y_COR - 4);
    g.fillRect(div2x, Y_COR + 2, 1, Y_CTL - Y_COR - 4);
    g.setOpacity(1.0f);

    // ── BUFFER LABEL ──
    g.setOpacity(sectionAlpha_[4]);
    g.setColour(dim);
    g.setFont(laf_.displayFont.withHeight(8.0f));
    g.drawText("BUFFER", PD, Y_CTL + 12, 50, 12, juce::Justification::centredLeft);
    g.setOpacity(1.0f);

    // ── FOOTER ──
    g.setOpacity(sectionAlpha_[5]);
    g.setColour(dim);
    g.setFont(laf_.bodyFont.withHeight(9.0f));
    g.drawText("MIDI CH", W/2 - 60, Y_BUF + 10, 50, 20, juce::Justification::centredRight);
    g.setOpacity(1.0f);
}

//==============================================================================
void CorruptAudioProcessorEditor::resized()
{
    const int W = getWidth();

    // ── SEQUENCER SECTION ──
    {
        int labelW = 44;
        int lenW   = 60;  // wider for +/- buttons
        int stepsX = PD + labelW;
        int stepsW = W - PD * 2 - labelW - lenW - 4;

        // Seq A — LEN order: + on top, number, - below
        int yA = Y_HDR + 12;
        seqDisplay_.setBounds(stepsX, yA, stepsW, 52);
        int lenX = W - PD - lenW;
        lenUpA_.setBounds(lenX, yA, lenW, 16);
        lenLabelA_.setBounds(lenX, yA + 16, lenW, 18);
        lenDownA_.setBounds(lenX, yA + 34, lenW, 16);

        // Seq B — same order
        int yB = Y_HDR + 80;
        seqDisplayB_.setBounds(stepsX, yB, stepsW, 52);
        lenUpB_.setBounds(lenX, yB, lenW, 16);
        lenLabelB_.setBounds(lenX, yB + 16, lenW, 18);
        lenDownB_.setBounds(lenX, yB + 34, lenW, 16);
    }

    // ── CORRUPTION ZONE ──
    {
        // Master knob
        masterKnob_.setBounds(PD, Y_SEQ + 24, 110, 106);

        // Sub-knobs
        int sx = 150, sw = 80;
        int sy = Y_SEQ + 20, sh = 100;
        pitchKnob_.setBounds(sx,        sy, sw, sh);
        gateKnob_.setBounds(sx + sw,    sy, sw, sh);
        velKnob_.setBounds(sx + sw * 2, sy, sw, sh);
        swingKnob_.setBounds(sx + sw * 3, sy, sw, sh);

        // Octave buttons stacked vertically
        int octDiv = W - 86;
        int octX = octDiv + 10;
        int octY = Y_SEQ + 24;
        for (int i = 0; i < 4; ++i)
            octaveBtns_[3 - i].setBounds(octX, octY + i * 28, 54, 26);
    }

    // ── CONTROLS ROW ──
    {
        int y = Y_COR + 18;
        int h = 30;

        // Scale: QTZ + 11 buttons
        int x = PD;
        qtzBtn_.setBounds(x, y, 32, h);
        x += 34;
        for (auto& b : scaleBtns_) {
            b.setBounds(x, y, 29, h);
            x += 30;
        }

        // Divider gap
        x += 18;

        // Key: 12 buttons
        for (auto& b : keyBtns_) {
            b.setBounds(x, y, 21, h);
            x += 22;
        }

        // Divider gap
        x += 18;

        // Clock: 5 buttons
        for (auto& b : clockBtns_) {
            b.setBounds(x, y, 26, h);
            x += 27;
        }
    }

    // ── BUFFER BAR ──
    {
        int y = Y_CTL + 8;
        int h = 30;
        int x = PD + 54;

        int slotW = (W - PD * 2 - 54 - 140) / 8;
        for (auto& b : bufferBtns_) {
            b.setBounds(x, y, slotW - 3, h);
            x += slotW;
        }
        x += 8;
        saveBtn_.setBounds(x, y, 42, h);
        x += 46;
        clearBtn_.setBounds(x, y, 34, h);
        x += 38;
        resetBtn_.setBounds(x, y, 34, h);
    }

    // ── FOOTER — compact single row ──
    {
        int y = Y_BUF + 8;
        int h = 24;
        footerLeft_.setBounds(PD, y, 50, h);
        footerRight_.setBounds(W - PD - 50, y, 50, h);

        int cx = W / 2;
        midiChDown_.setBounds(cx - 4, y + 2, 20, h - 4);
        midiChLabel_.setBounds(cx + 18, y + 2, 28, h - 4);
        midiChUp_.setBounds(cx + 48, y + 2, 20, h - 4);
    }
}

//==============================================================================
void CorruptAudioProcessorEditor::generateGrainTexture()
{
    int w = getWidth(), h = getHeight();
    grainTexture_ = juce::Image(juce::Image::ARGB, w, h, true);
    juce::Image::BitmapData pixels(grainTexture_, juce::Image::BitmapData::writeOnly);
    juce::Random rng(42);
    for (int y = 0; y < h; ++y)
        for (int x = 0; x < w; ++x) {
            uint8_t v = static_cast<uint8_t>(rng.nextInt(256));
            uint8_t a = static_cast<uint8_t>(rng.nextInt(30) + 5);
            pixels.setPixelColour(x, y, juce::Colour(v, v, v, a));
        }
}

void CorruptAudioProcessorEditor::generateStepNoiseTexture()
{
    stepNoiseTexture_ = juce::Image(juce::Image::ARGB, 64, 64, true);
    juce::Image::BitmapData pixels(stepNoiseTexture_, juce::Image::BitmapData::writeOnly);
    juce::Random rng(99);
    for (int y = 0; y < 64; ++y)
        for (int x = 0; x < 64; ++x) {
            uint8_t v = static_cast<uint8_t>(rng.nextInt(256));
            pixels.setPixelColour(x, y, juce::Colour(v, v, v, (uint8_t)255));
        }
}
