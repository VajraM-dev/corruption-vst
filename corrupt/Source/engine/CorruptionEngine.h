#pragma once
#include "Sequencer.h"
#include <random>

class CorruptionEngine {
public:
    CorruptionEngine();

    void mutate(Sequencer& seq,
                float masterRate,
                float pitchRate,
                float gateRate,
                float velRate,
                float swingRate,
                int scaleIndex,
                int keyIndex,
                int octaveRange);

private:
    std::mt19937 rng_;

    uint8_t randomPitch(int scaleIndex, int keyIndex, int octaveRange);
};
