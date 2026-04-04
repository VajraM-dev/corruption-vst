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
