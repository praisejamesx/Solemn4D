"""Shared vocabulary for the four source classes, two dataset lanes and capabilities."""

from __future__ import annotations

# The four acquisition sources. Instruction documents are auxiliary existing
# material (asset_type=instruction_document), never a fifth trajectory source.
SOURCE_CLASSES = (
    "existing_artwork",
    "drawing_demonstration",
    "synthetic_demonstration",
    "user_interaction",
)

# Two datasets that overlap but are not interchangeable.
DATASET_LANES = (
    "visual_knowledge",    # what things look like / structure / style / relationships
    "drawing_competence",  # how to construct / manipulate / inspect / correct
)

CAPABILITIES = (
    "visual_understanding",
    "drawing_policy",
    "correction_improvement",
)

TRAJECTORY_TYPES = (
    "static_only",
    "instruction_only",
    "observed_process",
    "synthetic_process",
    "user_process",
)

TRAJECTORY_TYPE_BY_SOURCE = {
    "existing_artwork": "static_only",
    "drawing_demonstration": "observed_process",
    "synthetic_demonstration": "synthetic_process",
    "user_interaction": "user_process",
}

ACTION_SOURCES = ("observed", "synthetic", "user", "derived")

DEFAULT_ACTION_SOURCE_BY_SOURCE_CLASS = {
    "drawing_demonstration": "observed",
    "synthetic_demonstration": "synthetic",
    "user_interaction": "user",
}

PHASES = (
    "proportions",
    "major_forms",
    "pose",
    "color_block",
    "contours",
    "details",
    "correction",
    "cleanup",
    "inspection",
    "other",
)

EVALUATION_METRICS = (
    "geometry",
    "proportions",
    "recognizability",
    "visual_quality",
    "editability",
)


def lane_for_kind(kind: str) -> str:
    if kind == "drawing_trajectory":
        return "drawing_competence"
    return "visual_knowledge"


def trajectory_type_for(source_class: str, kind: str) -> str:
    if kind == "instruction_record":
        return "instruction_only"
    return TRAJECTORY_TYPE_BY_SOURCE.get(source_class, "static_only")


def capability_targets_for(kind: str, source_class: str, corrections: list[Any]) -> list[str]:
    if kind == "visual_asset":
        return ["visual_understanding"]
    if kind == "drawing_trajectory":
        caps = ["drawing_policy"]
        if corrections:
            caps.append("correction_improvement")
        return caps
    return []
