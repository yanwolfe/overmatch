//! The node that rounds a signal off instead of cutting it.

use bevy::prelude::Component;
use firewheel::channel_config::{ChannelConfig, ChannelCount};
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};

/// Each sample `x` becomes `out · (tanh(drive · x + bias) − tanh(bias))`. A bias bends the two
/// halves of a wave differently, which adds the even overtones too.
///
/// No oversampling: on the guns' recordings what it folds back lies 20 dB or more under the shot in
/// every octave (MEASURED against 16 times oversampled).
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct RoundingNode {
    pub drive: f32,
    pub bias: f32,
    pub out: f32,
}

impl RoundingNode {
    /// Leaves what is quiet as it is, and lets nothing past `ceiling`.
    pub(super) fn under(ceiling: f32) -> Self {
        Self {
            drive: ceiling.recip(),
            bias: 0.0,
            out: ceiling,
        }
    }
}

impl AudioNode for RoundingNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(AudioNodeInfo::new()
            .debug_name("rounding")
            .channel_config(ChannelConfig {
                num_inputs: ChannelCount::STEREO,
                num_outputs: ChannelCount::STEREO,
            }))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        _cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(Rounding(*self))
    }
}

struct Rounding(RoundingNode);

impl AudioNodeProcessor for Rounding {
    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        if info.in_silence_mask.all_channels_silent(2) {
            return ProcessStatus::ClearAllOutputs;
        }
        let RoundingNode { drive, bias, out } = self.0;
        let rest = bias.tanh();
        for (output, input) in buffers.outputs.iter_mut().zip(buffers.inputs) {
            for (rounded, sample) in output.iter_mut().zip(*input) {
                *rounded = out * ((drive * sample + bias).tanh() - rest);
            }
        }
        ProcessStatus::OutputsModified
    }
}
