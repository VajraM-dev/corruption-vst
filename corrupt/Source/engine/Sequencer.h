#pragma once
#include <array>
#include <cstdint>
#include <random>

struct Step {
    uint8_t pitch       = 60;   // MIDI note number 0-127
    bool    gate        = true;
    uint8_t velocity    = 100;  // 0-127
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
