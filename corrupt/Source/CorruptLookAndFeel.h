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
