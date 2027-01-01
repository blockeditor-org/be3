mod canvas;
mod raster;

pub use canvas::{
    BINDING_GAP, Canvas, CanvasArea, CanvasArrowhead, CanvasBinding, CanvasColor, CanvasComponent,
    CanvasContent, CanvasEntity, CanvasFill, CanvasGrid, CanvasGridSpacing, CanvasHue,
    CanvasLayerMove, CanvasLook, CanvasPathPoint, CanvasPoint, CanvasProfile, CanvasReader,
    CanvasSample, CanvasShape, CanvasStrokeStyle, CanvasStyle, CanvasTextAlign, CanvasTextSize,
    CanvasTextStyle, CanvasTextVerticalAlign, CanvasTextWeight, CanvasTone, CanvasTransform,
    CanvasWithin, Component, Entity, InfiniteCanvasOperation, PathPoint, PenStep,
    normalized_entity,
};
pub use raster::{
    CanvasPixel, CanvasPixelUpdate, CanvasRaster, CanvasRasterAnchor, DEFAULT_RASTER_SIZE,
    MAX_RASTER_PALETTE_COLORS, MAX_RASTER_SIZE, default_raster_palette, raster_dimensions,
};

be_sdk_type_guest::be_block_types![CanvasContent { undo }];

#[cfg(test)]
mod tests;
