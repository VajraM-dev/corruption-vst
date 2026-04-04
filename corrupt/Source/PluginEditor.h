#pragma once
#include <JuceHeader.h>
#include "PluginProcessor.h"
#include "CorruptLookAndFeel.h"

//==============================================================================
// Step cell grid for one sequencer row
class SequencerDisplayComponent : public juce::Component
{
public:
    std::function<void(int)> onStepClicked;

    void setDisplayState(const std::array<bool, 8>& gates,
                         const std::array<uint8_t, 8>& velocities,
                         int playhead, int length)
    {
        gates_      = gates;
        velocities_ = velocities;
        playhead_   = playhead;
        length_     = length;
        repaint();
    }

    void setNoiseAlpha(float alpha, const juce::Image* texture)
    {
        noiseAlpha_   = alpha;
        noiseTexture_ = texture;
        repaint();
    }

    void paint(juce::Graphics& g) override
    {
        int w = getWidth() / 8;
        int h = getHeight();

        for (int i = 0; i < 8; ++i)
        {
            juce::Rectangle<int> cell(i * w, 0, w - 2, h);
            bool active  = (i == playhead_);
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
                g.setColour(gate ? juce::Colour(0x33000000) : juce::Colour(0x20E0E0E0));
                g.fillRect(cell.getX(), cell.getBottom() - barH, cell.getWidth(), barH);
            }

            // Step number
            g.setColour(gate ? juce::Colour(0xFF0A0A0A) : juce::Colour(0xFF4A4A4A));
            g.setFont(juce::Font(10.0f));
            g.drawText(juce::String(i + 1),
                       cell.withTrimmedTop(cell.getHeight() - 14),
                       juce::Justification::centred);

            g.setOpacity(1.0f);
        }

        // Step noise overlay proportional to corrupt amount
        if (noiseAlpha_ > 0.01f && noiseTexture_ != nullptr && noiseTexture_->isValid()) {
            g.setOpacity(noiseAlpha_);
            for (int tx = 0; tx < getWidth(); tx += noiseTexture_->getWidth()) {
                for (int ty = 0; ty < getHeight(); ty += noiseTexture_->getHeight()) {
                    g.drawImage(*noiseTexture_, tx, ty,
                                noiseTexture_->getWidth(), noiseTexture_->getHeight(),
                                0, 0, noiseTexture_->getWidth(), noiseTexture_->getHeight());
                }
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

    float             noiseAlpha_   = 0.0f;
    const juce::Image* noiseTexture_ = nullptr;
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
    CorruptLookAndFeel laf_;

    // Sequencer displays
    SequencerDisplayComponent seqDisplay_;
    SequencerDisplayComponent seqDisplayB_;

    // Seq A controls
    juce::TextButton lenUpA_  { "+" };
    juce::TextButton lenDownA_{ "-" };
    juce::Label      lenLabelA_;

    // Seq B controls
    juce::TextButton lenUpB_  { "+" };
    juce::TextButton lenDownB_{ "-" };
    juce::Label      lenLabelB_;

    // Reset
    juce::TextButton resetBtn_{ "RST" };

    // Corruption knobs
    juce::Slider masterKnob_;
    juce::Slider pitchKnob_, gateKnob_, velKnob_, swingKnob_;

    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> masterAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> pitchAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> gateAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> velAttach_;
    std::unique_ptr<juce::AudioProcessorValueTreeState::SliderAttachment> swingAttach_;

    // Scale / key / octave controls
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

    // Clock + MIDI channel
    static constexpr const char* CLOCK_NAMES[] = {"1/4","1/8","1/16","1/32","T"};
    std::array<juce::TextButton, 5> clockBtns_;
    juce::TextButton  midiChDown_{"<"};
    juce::TextButton  midiChUp_{">"};
    juce::Label       midiChLabel_;

    // Buffer system
    std::array<juce::TextButton, 8> bufferBtns_;
    juce::TextButton saveBtn_{"SAVE"};
    juce::TextButton clearBtn_{"CLR"};

    // Footer labels (left / center / right)
    juce::Label footerLeft_;
    juce::Label footerRight_;

    // Visual effects
    juce::Image grainTexture_;
    juce::Image stepNoiseTexture_;
    float lastMasterCorrupt_ = 0.0f;
    juce::Random random_;

    // Fade-in animation
    std::array<float, 6> sectionAlpha_ = {0,0,0,0,0,0};
    bool fadeComplete_  = false;
    int  fadeTickCount_ = 0;

    void generateGrainTexture();
    void generateStepNoiseTexture();

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR(CorruptAudioProcessorEditor)
};
