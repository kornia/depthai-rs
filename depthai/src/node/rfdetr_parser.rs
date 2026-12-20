//! [`RfdetrParser`]: `dai::beta::node::RFDETRParser`, RF-DETR tensors to
//! [`ImgDetections`] with an instance mask.

use depthai_sys as sys;

use crate::error::{check, Result};
use crate::message::{ImgDetections, NnData};
use crate::nn_archive::NNArchive;
use crate::node::neural_network::build_output;
use crate::node::node_type;
use crate::port::Output;

node_type!(
    /// A `dai::beta::node::RFDETRParser`: decodes the output of a
    /// [`NeuralNetwork`](crate::node::NeuralNetwork) that runs an RF-DETR archive, on
    /// the device (on the host in a host-only pipeline).
    RfdetrParser,
    dai_pipeline_create_rfdetr_parser
);

impl RfdetrParser {
    /// `RFDETRParser::build(nnInput, archive)`: link `nn_out` into `input` and configure
    /// the parser from the archive, which must have exactly one RFDETRParser head.
    pub fn build_output(&self, nn_out: &Output<NnData>, archive: &NNArchive) -> Result<()> {
        build_output(
            &self.0,
            sys::dai_rfdetr_parser_build_output,
            nn_out,
            archive,
        )
    }

    /// Call it after [`build_output`](Self::build_output), which sets the archive's own threshold.
    pub fn set_confidence_threshold(&self, threshold: f32) -> Result<()> {
        check(unsafe { sys::dai_rfdetr_parser_set_confidence_threshold(self.0.raw(), threshold) })
    }

    /// Detections by descending score; see
    /// [`ImgDetections::segmentation_mask_width`] for the mask.
    pub fn out(&self) -> Result<Output<ImgDetections>> {
        self.0.output_required("out")
    }
}
