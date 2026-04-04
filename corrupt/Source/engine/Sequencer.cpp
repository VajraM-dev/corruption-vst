#include "Sequencer.h"
#include <algorithm>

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
