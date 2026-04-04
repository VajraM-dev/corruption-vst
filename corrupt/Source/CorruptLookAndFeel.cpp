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

    juce::Colour fill = active        ? juce::Colour(ACCENT)    :
                        isDown        ? juce::Colour(0xFF3A3A3A) :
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
