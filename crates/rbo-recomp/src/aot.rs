//! Group: bounded startup AOT generation. Source instructions are decoded only at
//! build time. Runtime addresses select compiled blocks, never original bytecodes.
use crate::{executable_bytes, read_exe, sha256, validate_destination, Result, BASE_SHA256};
use iced_x86::{
    Code, Decoder, DecoderOptions, Instruction, MemorySize, Mnemonic, OpKind, Register,
};
use object::endian::LittleEndian as LE;
use object::read::pe::{Import as PeImport, PeFile32};
use object::{Object, ObjectSection};
use rbo_runtime::{
    image::{Import, Segment},
    ImageManifest, Permission,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

mod block_dispatch;

pub const ENTRY: u32 = 0x46DBD0;
pub const STOP: u32 = 0x46DC94;

#[derive(Clone, Copy)]
struct Function {
    start: u32,
    end: u32,
    group: &'static str,
    name: &'static str,
}
const FUNCTIONS: [Function; 2] = [
    Function {
        start: ENTRY,
        end: STOP,
        group: "application_startup",
        name: "application_prefix",
    },
    Function {
        start: 0x46DB90,
        end: 0x46DBAF,
        group: "callback_registry",
        name: "store_indexed_pointer",
    },
];

const PAC_FUNCTIONS: [Function; 4] = [
    Function {
        start: 0x4229E0,
        end: 0x422AF0,
        group: "resource_archives",
        name: "read_pac_directory",
    },
    Function {
        start: 0x4234C0,
        end: 0x4234E7,
        group: "file_wrappers",
        name: "open_read",
    },
    Function {
        start: 0x423520,
        end: 0x42354B,
        group: "file_wrappers",
        name: "read_file",
    },
    Function {
        start: 0x4235B0,
        end: 0x4235BE,
        group: "file_wrappers",
        name: "file_size",
    },
];
const WINDOW_FUNCTIONS: [Function; 4] = [
    Function {
        start: 0x46dd70,
        end: 0x46e13a,
        group: "window_messages",
        name: "window_procedure",
    },
    Function {
        start: 0x438d70,
        end: 0x438ef4,
        group: "engine_messages",
        name: "registered_engine_handler",
    },
    Function {
        start: 0x402fb0,
        end: 0x402fb6,
        group: "system_configuration",
        name: "read_first_configuration_word",
    },
    Function {
        start: 0x438d50,
        end: 0x438d60,
        group: "engine_messages",
        name: "mark_window_transition",
    },
];
const CREATE_FUNCTIONS: [Function; 3] = [
    Function {
        start: ENTRY,
        end: 0x46DCDC,
        group: "application_startup",
        name: "through_window_creation",
    },
    Function {
        start: 0x46DB90,
        end: 0x46DBAF,
        group: "callback_registry",
        name: "store_indexed_pointer",
    },
    Function {
        start: 0x46DD70,
        end: 0x46E13A,
        group: "window_messages",
        name: "window_procedure",
    },
];
const LIFECYCLE_FUNCTIONS: [Function; 3] = [
    Function {
        start: ENTRY,
        end: 0x46DD07,
        group: "application_startup",
        name: "through_window_focus",
    },
    Function {
        start: 0x46DB90,
        end: 0x46DBAF,
        group: "callback_registry",
        name: "store_indexed_pointer",
    },
    Function {
        start: 0x46DD70,
        end: 0x46E13A,
        group: "window_messages",
        name: "window_procedure",
    },
];
const TIMER_FUNCTIONS: [Function; 12] = [
    Function {
        start: 0x45F6F0,
        end: 0x45F6F6,
        group: "timer_gates",
        name: "read_milliseconds",
    },
    Function {
        start: 0x45F700,
        end: 0x45F717,
        group: "timer_gates",
        name: "read_counter",
    },
    Function {
        start: 0x45F720,
        end: 0x45F764,
        group: "timer_gates",
        name: "initialize_gate",
    },
    Function {
        start: 0x45F770,
        end: 0x45F86B,
        group: "timer_gates",
        name: "initialize_qpc",
    },
    Function {
        start: 0x45F870,
        end: 0x45F8DD,
        group: "timer_gates",
        name: "initialize_milliseconds",
    },
    Function {
        start: 0x45F900,
        end: 0x45F923,
        group: "timer_gates",
        name: "query_gate",
    },
    Function {
        start: 0x45F930,
        end: 0x45F9BD,
        group: "timer_gates",
        name: "query_qpc",
    },
    Function {
        start: 0x45F9C0,
        end: 0x45FA4F,
        group: "timer_gates",
        name: "compare_counter_interval",
    },
    Function {
        start: 0x45FA50,
        end: 0x45FA97,
        group: "timer_gates",
        name: "query_milliseconds",
    },
    Function {
        start: 0x45FAA0,
        end: 0x45FADF,
        group: "timer_gates",
        name: "compare_millisecond_interval",
    },
    Function {
        start: 0x470210,
        end: 0x4702BA,
        group: "crt_integer_helpers",
        name: "signed_divide64",
    },
    Function {
        start: 0x4703C0,
        end: 0x4703F4,
        group: "crt_integer_helpers",
        name: "multiply64",
    },
];
const SEED_FUNCTIONS: [Function; 6] = [
    Function {
        start: 0x46DBB0,
        end: 0x46DBC1,
        group: "crt_calendar",
        name: "seed_from_calendar",
    },
    Function {
        start: 0x47141C,
        end: 0x471426,
        group: "crt_calendar",
        name: "store_seed",
    },
    Function {
        start: 0x471426,
        end: 0x471502,
        group: "crt_calendar",
        name: "read_calendar_time",
    },
    Function {
        start: 0x474A0B,
        end: 0x474ACD,
        group: "crt_calendar",
        name: "calendar_to_seconds",
    },
    Function {
        start: 0x47753C,
        end: 0x477551,
        group: "crt_calendar",
        name: "initialize_timezone_once",
    },
    Function {
        start: 0x477551,
        end: 0x4777AF,
        group: "crt_calendar",
        name: "initialize_timezone",
    },
];
const PRE_ENGINE_FUNCTIONS: [Function; 10] = [
    Function {
        start: ENTRY,
        end: 0x46DD19,
        group: "application_startup",
        name: "through_pre_engine",
    },
    Function {
        start: 0x46DB90,
        end: 0x46DBAF,
        group: "callback_registry",
        name: "store_indexed_pointer",
    },
    Function {
        start: 0x46DD70,
        end: 0x46E13A,
        group: "window_messages",
        name: "window_procedure",
    },
    Function {
        start: 0x46DAC0,
        end: 0x46DB8C,
        group: "window_messages",
        name: "pump_pending_messages",
    },
    SEED_FUNCTIONS[0],
    SEED_FUNCTIONS[1],
    SEED_FUNCTIONS[2],
    SEED_FUNCTIONS[3],
    SEED_FUNCTIONS[4],
    SEED_FUNCTIONS[5],
];
const ENGINE_PREFIX_FUNCTIONS: [Function; 14] = [
    Function {
        start: ENTRY,
        end: 0x46DD1E,
        group: "application_startup",
        name: "through_engine_entry_call",
    },
    PRE_ENGINE_FUNCTIONS[1],
    PRE_ENGINE_FUNCTIONS[2],
    PRE_ENGINE_FUNCTIONS[3],
    PRE_ENGINE_FUNCTIONS[4],
    PRE_ENGINE_FUNCTIONS[5],
    PRE_ENGINE_FUNCTIONS[6],
    PRE_ENGINE_FUNCTIONS[7],
    PRE_ENGINE_FUNCTIONS[8],
    PRE_ENGINE_FUNCTIONS[9],
    Function {
        start: 0x439B60,
        end: 0x439ECE,
        group: "game_initialization",
        name: "engine_initialization_and_loop",
    },
    Function {
        start: 0x438710,
        end: 0x43871B,
        group: "game_initialization",
        name: "clear_transition_flag",
    },
    Function {
        start: 0x432590,
        end: 0x4325A9,
        group: "timer_configuration",
        name: "set_calculation_parameter",
    },
    Function {
        start: 0x4325C0,
        end: 0x4325D9,
        group: "timer_configuration",
        name: "set_presentation_parameter",
    },
];
const SYSTEM_FUNCTIONS: [Function; 12] = [
    Function {
        start: 0x4318B0,
        end: 0x43198C,
        group: "system_save",
        name: "read_system_data",
    },
    Function {
        start: 0x431880,
        end: 0x4318A5,
        group: "system_save",
        name: "initialize_defaults",
    },
    Function {
        start: 0x431740,
        end: 0x431755,
        group: "system_save",
        name: "initialize_first_fields",
    },
    Function {
        start: 0x431780,
        end: 0x43178B,
        group: "system_save",
        name: "clear_first_flag",
    },
    Function {
        start: 0x4317E0,
        end: 0x4317F1,
        group: "system_save",
        name: "clear_flag_array",
    },
    Function {
        start: 0x4317B0,
        end: 0x4317BB,
        group: "system_save",
        name: "clear_last_flag",
    },
    Function {
        start: 0x460190,
        end: 0x4601F4,
        group: "data_transform",
        name: "xor_payload_and_sum",
    },
    Function {
        start: 0x45F5D0,
        end: 0x45F61C,
        group: "data_transform",
        name: "advance_integer_state",
    },
    Function {
        start: 0x4234C0,
        end: 0x4234E7,
        group: "file_wrappers",
        name: "open_read",
    },
    Function {
        start: 0x423520,
        end: 0x42354B,
        group: "file_wrappers",
        name: "read_file",
    },
    Function {
        start: 0x4235B0,
        end: 0x4235BE,
        group: "file_wrappers",
        name: "file_size",
    },
    Function {
        start: 0x423580,
        end: 0x42358C,
        group: "file_wrappers",
        name: "close_file",
    },
];
const ENGINE_SYSTEM_FUNCTIONS: [Function; 26] = [
    ENGINE_PREFIX_FUNCTIONS[0],
    ENGINE_PREFIX_FUNCTIONS[1],
    ENGINE_PREFIX_FUNCTIONS[2],
    ENGINE_PREFIX_FUNCTIONS[3],
    ENGINE_PREFIX_FUNCTIONS[4],
    ENGINE_PREFIX_FUNCTIONS[5],
    ENGINE_PREFIX_FUNCTIONS[6],
    ENGINE_PREFIX_FUNCTIONS[7],
    ENGINE_PREFIX_FUNCTIONS[8],
    ENGINE_PREFIX_FUNCTIONS[9],
    ENGINE_PREFIX_FUNCTIONS[10],
    ENGINE_PREFIX_FUNCTIONS[11],
    ENGINE_PREFIX_FUNCTIONS[12],
    ENGINE_PREFIX_FUNCTIONS[13],
    SYSTEM_FUNCTIONS[0],
    SYSTEM_FUNCTIONS[1],
    SYSTEM_FUNCTIONS[2],
    SYSTEM_FUNCTIONS[3],
    SYSTEM_FUNCTIONS[4],
    SYSTEM_FUNCTIONS[5],
    SYSTEM_FUNCTIONS[6],
    SYSTEM_FUNCTIONS[7],
    SYSTEM_FUNCTIONS[8],
    SYSTEM_FUNCTIONS[9],
    SYSTEM_FUNCTIONS[10],
    SYSTEM_FUNCTIONS[11],
];
const ENGINE_CONFIG_FUNCTIONS: [Function; 289] = [
    ENGINE_SYSTEM_FUNCTIONS[0],
    ENGINE_SYSTEM_FUNCTIONS[1],
    ENGINE_SYSTEM_FUNCTIONS[2],
    ENGINE_SYSTEM_FUNCTIONS[3],
    ENGINE_SYSTEM_FUNCTIONS[4],
    ENGINE_SYSTEM_FUNCTIONS[5],
    ENGINE_SYSTEM_FUNCTIONS[6],
    ENGINE_SYSTEM_FUNCTIONS[7],
    ENGINE_SYSTEM_FUNCTIONS[8],
    ENGINE_SYSTEM_FUNCTIONS[9],
    ENGINE_SYSTEM_FUNCTIONS[10],
    ENGINE_SYSTEM_FUNCTIONS[11],
    ENGINE_SYSTEM_FUNCTIONS[12],
    ENGINE_SYSTEM_FUNCTIONS[13],
    ENGINE_SYSTEM_FUNCTIONS[14],
    ENGINE_SYSTEM_FUNCTIONS[15],
    ENGINE_SYSTEM_FUNCTIONS[16],
    ENGINE_SYSTEM_FUNCTIONS[17],
    ENGINE_SYSTEM_FUNCTIONS[18],
    ENGINE_SYSTEM_FUNCTIONS[19],
    ENGINE_SYSTEM_FUNCTIONS[20],
    ENGINE_SYSTEM_FUNCTIONS[21],
    ENGINE_SYSTEM_FUNCTIONS[22],
    ENGINE_SYSTEM_FUNCTIONS[23],
    ENGINE_SYSTEM_FUNCTIONS[24],
    ENGINE_SYSTEM_FUNCTIONS[25],
    Function {
        start: 0x402e30,
        end: 0x402eaa,
        group: "system_configuration",
        name: "initialize_configuration",
    },
    Function {
        start: 0x402eb0,
        end: 0x402f3a,
        group: "system_configuration",
        name: "read_configuration",
    },
    Function {
        start: 0x403230,
        end: 0x403236,
        group: "system_configuration",
        name: "read_final_configuration_word",
    },
    Function {
        start: 0x4031f0,
        end: 0x4031f6,
        group: "system_configuration",
        name: "read_rate_configuration_word",
    },
    Function {
        start: 0x40d6a0,
        end: 0x40d6aa,
        group: "configuration_application",
        name: "copy_first_parameter",
    },
    Function {
        start: 0x40d6b0,
        end: 0x40d6ba,
        group: "configuration_application",
        name: "copy_second_parameter",
    },
    Function {
        start: 0x46c770,
        end: 0x46c7c5,
        group: "ime_initialization",
        name: "detach_input_context",
    },
    Function {
        start: 0x46fdd8,
        end: 0x46fdde,
        group: "ime_import_thunks",
        name: "get_context",
    },
    Function {
        start: 0x46fdd2,
        end: 0x46fdd8,
        group: "ime_import_thunks",
        name: "set_open_status",
    },
    Function {
        start: 0x46fdcc,
        end: 0x46fdd2,
        group: "ime_import_thunks",
        name: "associate_context",
    },
    Function {
        start: 0x46fdc6,
        end: 0x46fdcc,
        group: "ime_import_thunks",
        name: "get_default_window",
    },
    Function {
        start: 0x46fdde,
        end: 0x46fde4,
        group: "ime_import_thunks",
        name: "release_context",
    },
    WINDOW_FUNCTIONS[1],
    WINDOW_FUNCTIONS[2],
    WINDOW_FUNCTIONS[3],
    Function {
        start: 0x46dd60,
        end: 0x46dd6a,
        group: "engine_messages",
        name: "register_primary_handler",
    },
    Function {
        start: 0x46c7d0,
        end: 0x46c7f5,
        group: "ime_initialization",
        name: "release_input_context",
    },
    Function {
        start: 0x46c800,
        end: 0x46c81b,
        group: "window_icon",
        name: "set_window_icon",
    },
    Function {
        start: 0x439ed0,
        end: 0x43aee4,
        group: "local_configuration",
        name: "read_optional_root_commands",
    },
    Function {
        start: 0x46ff30,
        end: 0x46ff5f,
        group: "stack_support",
        name: "probe_and_allocate_stack",
    },
    Function {
        start: 0x45bd80,
        end: 0x45bd8a,
        group: "audio_configuration",
        name: "set_music_suppression_flag",
    },
    Function {
        start: 0x45f370,
        end: 0x45f448,
        group: "local_configuration",
        name: "scan_command_token",
    },
    Function {
        start: 0x414330,
        end: 0x41445e,
        group: "display_query",
        name: "query_current_display_mode",
    },
    Function {
        start: 0x46e2c0,
        end: 0x46e2c6,
        group: "display_query",
        name: "create_directdraw_thunk",
    },
    Function {
        start: 0x4389e0,
        end: 0x438a4c,
        group: "input_state",
        name: "initialize_device_stage",
    },
    Function {
        start: 0x436a90,
        end: 0x436ab2,
        group: "input_state",
        name: "initialize_device_state",
    },
    Function {
        start: 0x436ac0,
        end: 0x436ca1,
        group: "input_state",
        name: "allocate_device_arrays",
    },
    Function {
        start: 0x436cb0,
        end: 0x436dec,
        group: "input_state",
        name: "clear_device_arrays",
    },
    Function {
        start: 0x4703ff,
        end: 0x47040d,
        group: "allocation_wrappers",
        name: "allocate_with_handler_flag",
    },
    Function {
        start: 0x436e40,
        end: 0x436fed,
        group: "input_manager",
        name: "initialize_window_device_manager",
    },
    Function {
        start: 0x415e70,
        end: 0x415e80,
        group: "input_manager",
        name: "construct_input_manager",
    },
    Function {
        start: 0x415ea0,
        end: 0x415ecf,
        group: "input_manager",
        name: "create_input_interface",
    },
    Function {
        start: 0x46e2c6,
        end: 0x46e2cc,
        group: "input_manager",
        name: "create_directinput_thunk",
    },
    Function {
        start: 0x415ed0,
        end: 0x415f95,
        group: "keyboard_initialization",
        name: "construct_system_keyboard",
    },
    Function {
        start: 0x4165b0,
        end: 0x4165c2,
        group: "keyboard_initialization",
        name: "construct_keyboard_state",
    },
    Function {
        start: 0x4162b0,
        end: 0x4162da,
        group: "input_state",
        name: "construct_base_device_state",
    },
    Function {
        start: 0x416600,
        end: 0x416662,
        group: "keyboard_initialization",
        name: "bind_keyboard_data_format",
    },
    Function {
        start: 0x416360,
        end: 0x4163b1,
        group: "input_state",
        name: "bind_base_device_state",
    },
    Function {
        start: 0x4163c0,
        end: 0x41641e,
        group: "input_state",
        name: "set_device_cooperative_flags",
    },
    Function {
        start: 0x416500,
        end: 0x416599,
        group: "input_state",
        name: "prepare_device_event_buffer",
    },
    Function {
        start: 0x416420,
        end: 0x416454,
        group: "input_state",
        name: "set_device_acquisition",
    },
    Function {
        start: 0x4168e0,
        end: 0x4168e5,
        group: "input_state",
        name: "keyboard_poll_thunk",
    },
    Function {
        start: 0x416460,
        end: 0x4164f2,
        group: "input_state",
        name: "poll_device_state",
    },
    Function {
        start: 0x415fa0,
        end: 0x416065,
        group: "mouse_initialization",
        name: "construct_system_mouse",
    },
    Function {
        start: 0x416690,
        end: 0x4166a2,
        group: "mouse_initialization",
        name: "construct_mouse_state",
    },
    Function {
        start: 0x4166e0,
        end: 0x416735,
        group: "mouse_initialization",
        name: "bind_mouse_data_format",
    },
    Function {
        start: 0x416770,
        end: 0x4167a7,
        group: "mouse_initialization",
        name: "poll_mouse_coordinates",
    },
    Function {
        start: 0x416740,
        end: 0x416767,
        group: "mouse_initialization",
        name: "accumulate_mouse_delta",
    },
    Function {
        start: 0x416070,
        end: 0x416188,
        group: "controller_initialization",
        name: "construct_selected_controller",
    },
    Function {
        start: 0x4167b0,
        end: 0x4167c2,
        group: "controller_initialization",
        name: "construct_controller_state",
    },
    Function {
        start: 0x416190,
        end: 0x41627b,
        group: "controller_initialization",
        name: "select_enumerated_controller",
    },
    Function {
        start: 0x4167d0,
        end: 0x4167ee,
        group: "input_cleanup",
        name: "delete_joystick_state",
    },
    Function {
        start: 0x4167f0,
        end: 0x4167fb,
        group: "input_cleanup",
        name: "destroy_joystick_state",
    },
    Function {
        start: 0x416300,
        end: 0x41635a,
        group: "input_cleanup",
        name: "destroy_base_device_state",
    },
    Function {
        start: 0x4703f4,
        end: 0x4703ff,
        group: "allocation_wrappers",
        name: "release_array",
    },
    Function {
        start: 0x437010,
        end: 0x4370cb,
        group: "input_bindings",
        name: "initialize_player_device_bindings",
    },
    Function {
        start: 0x437250,
        end: 0x4372f6,
        group: "input_bindings",
        name: "initialize_player_button_masks",
    },
    Function {
        start: 0x4373d0,
        end: 0x43771f,
        group: "input_bindings",
        name: "assign_player_device",
    },
    Function {
        start: 0x416870,
        end: 0x4168e0,
        group: "joystick_initialization",
        name: "bind_joystick_data_format",
    },
    Function {
        start: 0x416800,
        end: 0x416868,
        group: "joystick_initialization",
        name: "configure_axis_range_callback",
    },
    Function {
        start: 0x416280,
        end: 0x4162b0,
        group: "input_manager",
        name: "query_joystick_connection",
    },
    Function {
        start: 0x4165a0,
        end: 0x4165a4,
        group: "input_state",
        name: "device_guid_address",
    },
    Function {
        start: 0x438d00,
        end: 0x438d10,
        group: "input_configuration",
        name: "load_control_configuration",
    },
    Function {
        start: 0x438a50,
        end: 0x438cff,
        group: "input_configuration",
        name: "restore_control_bindings",
    },
    Function {
        start: 0x437860,
        end: 0x4378d3,
        group: "input_configuration",
        name: "read_control_config_file",
    },
    Function {
        start: 0x436ff0,
        end: 0x437004,
        group: "input_configuration",
        name: "has_player_controller",
    },
    Function {
        start: 0x437380,
        end: 0x4373ce,
        group: "input_configuration",
        name: "set_binding_fields",
    },
    Function {
        start: 0x437300,
        end: 0x437320,
        group: "input_configuration",
        name: "get_binding_type",
    },
    Function {
        start: 0x437320,
        end: 0x437341,
        group: "input_configuration",
        name: "get_binding_code",
    },
    Function {
        start: 0x437350,
        end: 0x437371,
        group: "input_configuration",
        name: "get_binding_modifier",
    },
    Function {
        start: 0x4378e0,
        end: 0x437937,
        group: "input_configuration",
        name: "write_control_config_file",
    },
    Function {
        start: 0x4234f0,
        end: 0x423517,
        group: "config_file_wrappers",
        name: "open_configuration_write",
    },
    Function {
        start: 0x423550,
        end: 0x42357b,
        group: "config_file_wrappers",
        name: "write_file",
    },
    Function {
        start: 0x438890,
        end: 0x4389d5,
        group: "audio_resource_setup",
        name: "initialize_audio_and_archives",
    },
    Function {
        start: 0x45f540,
        end: 0x45f584,
        group: "random_seed",
        name: "next_clock_mixed_seed",
    },
    Function {
        start: 0x45f590,
        end: 0x45f5a7,
        group: "random_seed",
        name: "store_player_seed",
    },
    TIMER_FUNCTIONS[0],
    TIMER_FUNCTIONS[1],
    TIMER_FUNCTIONS[2],
    TIMER_FUNCTIONS[3],
    TIMER_FUNCTIONS[4],
    TIMER_FUNCTIONS[5],
    TIMER_FUNCTIONS[6],
    TIMER_FUNCTIONS[7],
    TIMER_FUNCTIONS[8],
    TIMER_FUNCTIONS[9],
    TIMER_FUNCTIONS[10],
    TIMER_FUNCTIONS[11],
    Function {
        start: 0x45cbb0,
        end: 0x45cc16,
        group: "audio_initialization",
        name: "initialize_audio_state",
    },
    Function {
        start: 0x45c4e0,
        end: 0x45c53c,
        group: "audio_initialization",
        name: "allocate_audio_channel_table",
    },
    Function {
        start: 0x45f8e0,
        end: 0x45f900,
        group: "timing",
        name: "initialize_started_timer",
    },
    Function {
        start: 0x45fc60,
        end: 0x45fc81,
        group: "timing",
        name: "restart_timer",
    },
    Function {
        start: 0x417130,
        end: 0x417185,
        group: "audio_initialization",
        name: "initialize_sound_system",
    },
    Function {
        start: 0x4170f0,
        end: 0x417128,
        group: "audio_initialization",
        name: "clear_sound_tables",
    },
    Function {
        start: 0x417190,
        end: 0x4171c8,
        group: "audio_initialization",
        name: "create_sound_interface",
    },
    Function {
        start: 0x46fdc0,
        end: 0x46fdc6,
        group: "audio_initialization",
        name: "directsound_factory_thunk",
    },
    Function {
        start: 0x416f40,
        end: 0x416f65,
        group: "audio_initialization",
        name: "prepare_audio_channel",
    },
    Function {
        start: 0x416a20,
        end: 0x416a21,
        group: "audio_initialization",
        name: "audio_channel_noop",
    },
    Function {
        start: 0x4171d0,
        end: 0x417240,
        group: "audio_initialization",
        name: "probe_primary_sound_buffer",
    },
    Function {
        start: 0x45c2d0,
        end: 0x45c2fd,
        group: "audio_initialization",
        name: "clear_audio_policy_tables",
    },
    Function {
        start: 0x45c100,
        end: 0x45c114,
        group: "audio_initialization",
        name: "configure_sound_effect_range",
    },
    Function {
        start: 0x45c120,
        end: 0x45c134,
        group: "audio_initialization",
        name: "configure_music_range",
    },
    Function {
        start: 0x423730,
        end: 0x4237e7,
        group: "resource_initialization",
        name: "initialize_resource_slots",
    },
    Function {
        start: 0x423a70,
        end: 0x423a9c,
        group: "resource_initialization",
        name: "initialize_resource_descriptor",
    },
    Function {
        start: 0x424160,
        end: 0x42416a,
        group: "resource_initialization",
        name: "set_archive_search_scope",
    },
    Function {
        start: 0x4031e0,
        end: 0x4031e6,
        group: "resource_initialization",
        name: "get_archive_configuration_flags",
    },
    Function {
        start: 0x45bda0,
        end: 0x45bdaa,
        group: "audio_initialization",
        name: "set_music_suppression",
    },
    Function {
        start: 0x4238b0,
        end: 0x423918,
        group: "resource_archives",
        name: "register_pac_archive",
    },
    PAC_FUNCTIONS[0],
    Function {
        start: 0x426930,
        end: 0x42693f,
        group: "script_initialization",
        name: "initialize_script_callback_context",
    },
    Function {
        start: 0x4246d0,
        end: 0x4246e8,
        group: "script_initialization",
        name: "clear_script_execution_slots",
    },
    Function {
        start: 0x4252a0,
        end: 0x425314,
        group: "script_loading",
        name: "invoke_named_script_entry",
    },
    Function {
        start: 0x4248b0,
        end: 0x424caa,
        group: "script_loading",
        name: "find_or_load_script_module",
    },
    Function {
        start: 0x424210,
        end: 0x424232,
        group: "resource_io",
        name: "open_named_resource",
    },
    RESOURCE_FUNCTIONS[0],
    RESOURCE_FUNCTIONS[1],
    RESOURCE_FUNCTIONS[2],
    RESOURCE_FUNCTIONS[3],
    RESOURCE_FUNCTIONS[4],
    RESOURCE_READ_FUNCTIONS[6],
    Function {
        start: 0x423bc0,
        end: 0x423bf0,
        group: "resource_io",
        name: "close_resource_descriptor",
    },
    Function {
        start: 0x423d10,
        end: 0x423d3b,
        group: "resource_io",
        name: "open_resource_status",
    },
    RESOURCE_READ_FUNCTIONS[7],
    RESOURCE_READ_FUNCTIONS[8],
    RESOURCE_READ_FUNCTIONS[13],
    Function {
        start: 0x424240,
        end: 0x424262,
        group: "resource_io",
        name: "read_current_resource",
    },
    Function {
        start: 0x423d00,
        end: 0x423d08,
        group: "resource_io",
        name: "current_resource_offset",
    },
    // Group: module lifetime. The loader discards a previous slot before publishing new data.
    Function {
        start: 0x4242a0,
        end: 0x4242b3,
        group: "resource_io",
        name: "close_current_resource",
    },
    Function {
        start: 0x424d40,
        end: 0x424e41,
        group: "script_lifetime",
        name: "release_script_modules",
    },
    Function {
        start: 0x424760,
        end: 0x42478b,
        group: "script_lifetime",
        name: "find_execution_for_module",
    },
    Function {
        start: 0x4246b0,
        end: 0x4246cc,
        group: "script_lifetime",
        name: "clear_script_execution_slot",
    },
    // Group: prepare a named script call. Bytecode dispatch is a later boundary.
    Function {
        start: 0x424790,
        end: 0x424796,
        group: "script_context",
        name: "get_current_script_context",
    },
    Function {
        start: 0x424610,
        end: 0x424668,
        group: "script_context",
        name: "allocate_script_context",
    },
    Function {
        start: 0x424850,
        end: 0x4248ae,
        group: "script_context",
        name: "activate_ready_script_context",
    },
    Function {
        start: 0x4247e0,
        end: 0x424846,
        group: "script_context",
        name: "bind_script_context_pointers",
    },
    Function {
        start: 0x424670,
        end: 0x4246ad,
        group: "script_context",
        name: "set_script_context_name",
    },
    Function {
        start: 0x425320,
        end: 0x4253b7,
        group: "script_entry",
        name: "prepare_named_script_call",
    },
    Function {
        start: 0x425010,
        end: 0x4250f1,
        group: "script_entry",
        name: "find_script_entry_offset",
    },
    Function {
        start: 0x427c90,
        end: 0x427d46,
        group: "script_entry",
        name: "push_script_call_frame",
    },
    Function {
        start: 0x4268d0,
        end: 0x426926,
        group: "script_errors",
        name: "report_script_stack_error",
    },
    Function {
        start: 0x424cb0,
        end: 0x424d1b,
        group: "script_entry",
        name: "bind_script_module_code",
    },
    // Original FOB interpreter is compiled as native Rust; it is not an x86 interpreter.
    Function {
        start: 0x428ec0,
        end: 0x428f0a,
        group: "script_dispatch",
        name: "run_script_contexts",
    },
    Function {
        start: 0x428aa0,
        end: 0x428e54,
        group: "script_dispatch",
        name: "dispatch_script_instruction",
    },
    // Typed operand dispatch. Only reached operand paths receive differential acceptance.
    Function {
        start: 0x428210,
        end: 0x428254,
        group: "script_operands",
        name: "read_script_operand",
    },
    Function {
        start: 0x4267e0,
        end: 0x4268ae,
        group: "script_operands",
        name: "read_script_integer_literal",
    },
    Function {
        start: 0x42a3b0,
        end: 0x42a4aa,
        group: "script_operands",
        name: "read_script_numeric_operand",
    },
    Function {
        start: 0x425560,
        end: 0x4257b8,
        group: "script_operands",
        name: "read_script_variable_operand",
    },
    Function {
        start: 0x426370,
        end: 0x4263c2,
        group: "script_operands",
        name: "read_script_indexed_operand_a",
    },
    Function {
        start: 0x4263d0,
        end: 0x426422,
        group: "script_operands",
        name: "read_script_indexed_operand_b",
    },
    Function {
        start: 0x426500,
        end: 0x426790,
        group: "script_operands",
        name: "read_script_platform_operand",
    },
    // Operator dispatch tails are explicit source functions; acceptance is per reached path.
    Function {
        start: 0x427b60,
        end: 0x427c14,
        group: "script_stack",
        name: "dispatch_script_stack_operation",
    },
    Function {
        start: 0x426a50,
        end: 0x426aab,
        group: "script_stack",
        name: "script_stack_operation_00426a50",
    },
    Function {
        start: 0x426ab0,
        end: 0x426b0d,
        group: "script_stack",
        name: "script_stack_operation_00426ab0",
    },
    Function {
        start: 0x426b10,
        end: 0x426b50,
        group: "script_stack",
        name: "script_stack_operation_00426b10",
    },
    Function {
        start: 0x426b50,
        end: 0x426b90,
        group: "script_stack",
        name: "script_stack_operation_00426b50",
    },
    Function {
        start: 0x426b90,
        end: 0x426bd1,
        group: "script_stack",
        name: "script_stack_operation_00426b90",
    },
    Function {
        start: 0x426be0,
        end: 0x426c21,
        group: "script_stack",
        name: "script_stack_operation_00426be0",
    },
    Function {
        start: 0x426c30,
        end: 0x426c71,
        group: "script_stack",
        name: "script_stack_operation_00426c30",
    },
    Function {
        start: 0x426c80,
        end: 0x426cc1,
        group: "script_stack",
        name: "script_stack_operation_00426c80",
    },
    Function {
        start: 0x426cd0,
        end: 0x426d11,
        group: "script_stack",
        name: "script_stack_operation_00426cd0",
    },
    Function {
        start: 0x426d20,
        end: 0x426d42,
        group: "script_stack",
        name: "script_stack_operation_00426d20",
    },
    Function {
        start: 0x426d90,
        end: 0x426f81,
        group: "script_stack",
        name: "script_stack_operation_00426d90",
    },
    Function {
        start: 0x427020,
        end: 0x4270ce,
        group: "script_stack",
        name: "script_stack_operation_00427020",
    },
    Function {
        start: 0x4270d0,
        end: 0x42717e,
        group: "script_stack",
        name: "script_stack_operation_004270d0",
    },
    Function {
        start: 0x427180,
        end: 0x42722b,
        group: "script_stack",
        name: "script_stack_operation_00427180",
    },
    Function {
        start: 0x427230,
        end: 0x4272de,
        group: "script_stack",
        name: "script_stack_operation_00427230",
    },
    Function {
        start: 0x4272e0,
        end: 0x42738e,
        group: "script_stack",
        name: "script_stack_operation_004272e0",
    },
    Function {
        start: 0x427390,
        end: 0x42743e,
        group: "script_stack",
        name: "script_stack_operation_00427390",
    },
    Function {
        start: 0x427440,
        end: 0x4274ee,
        group: "script_stack",
        name: "script_stack_operation_00427440",
    },
    Function {
        start: 0x4274f0,
        end: 0x42759e,
        group: "script_stack",
        name: "script_stack_operation_004274f0",
    },
    Function {
        start: 0x4275a0,
        end: 0x42764e,
        group: "script_stack",
        name: "script_stack_operation_004275a0",
    },
    Function {
        start: 0x427650,
        end: 0x4276b7,
        group: "script_stack",
        name: "script_stack_operation_00427650",
    },
    Function {
        start: 0x4276c0,
        end: 0x42776e,
        group: "script_stack",
        name: "script_stack_operation_004276c0",
    },
    Function {
        start: 0x427770,
        end: 0x4277da,
        group: "script_stack",
        name: "script_stack_operation_00427770",
    },
    Function {
        start: 0x4277e0,
        end: 0x42789e,
        group: "script_stack",
        name: "script_stack_operation_004277e0",
    },
    Function {
        start: 0x4278a0,
        end: 0x42795e,
        group: "script_stack",
        name: "script_stack_operation_004278a0",
    },
    Function {
        start: 0x427960,
        end: 0x427adb,
        group: "script_stack",
        name: "script_stack_operation_00427960",
    },
    Function {
        start: 0x426d50,
        end: 0x426d8a,
        group: "script_stack",
        name: "script_stack_operation_00426d50",
    },
    Function {
        start: 0x427b00,
        end: 0x427b60,
        group: "script_stack",
        name: "script_stack_operation_00427b00",
    },
    Function {
        start: 0x426a20,
        end: 0x426a46,
        group: "script_control_flow",
        name: "dispatch_script_relative_branch",
    },
    Function {
        start: 0x4269f0,
        end: 0x426a1b,
        group: "script_control_flow",
        name: "apply_script_relative_branch",
    },
    // FOB call/return dispatch, including explicit tails for currently unverified kinds.
    Function {
        start: 0x428190,
        end: 0x4281e8,
        group: "script_calls",
        name: "dispatch_script_call_or_return",
    },
    Function {
        start: 0x427d50,
        end: 0x427e44,
        group: "script_calls",
        name: "script_call_operation_00427d50",
    },
    Function {
        start: 0x427e60,
        end: 0x427f58,
        group: "script_calls",
        name: "script_call_operation_00427e60",
    },
    Function {
        start: 0x427f60,
        end: 0x427f85,
        group: "script_calls",
        name: "script_call_operation_00427f60",
    },
    Function {
        start: 0x427f90,
        end: 0x428024,
        group: "script_calls",
        name: "script_call_operation_00427f90",
    },
    Function {
        start: 0x428030,
        end: 0x42809f,
        group: "script_calls",
        name: "script_call_operation_00428030",
    },
    Function {
        start: 0x4280a0,
        end: 0x42811b,
        group: "script_calls",
        name: "script_call_operation_004280a0",
    },
    Function {
        start: 0x428120,
        end: 0x42818a,
        group: "script_calls",
        name: "script_call_operation_00428120",
    },
    Function {
        start: 0x42a360,
        end: 0x42a3a5,
        group: "script_calls",
        name: "script_call_operation_0042a360",
    },
    // Error presentation: preserve original guards; no renderer is claimed by compiling these paths.
    Function {
        start: 0x415310,
        end: 0x415374,
        group: "script_error_presentation",
        name: "script_diagnostic_00415310",
    },
    Function {
        start: 0x415380,
        end: 0x415394,
        group: "script_error_presentation",
        name: "script_diagnostic_00415380",
    },
    // Two output pointers receive A807F0 and A807F4 in source order. No calls;
    // the descriptive group does not establish that this caller is an error path.
    Function {
        start: 0x4153a0,
        end: 0x4153b8,
        group: "script_error_presentation",
        name: "copy_text_state_004153a0",
    },
    Function {
        start: 0x415b20,
        end: 0x415b84,
        group: "script_error_presentation",
        name: "script_diagnostic_00415b20",
    },
    Function {
        start: 0x415b90,
        end: 0x415bf4,
        group: "script_error_presentation",
        name: "script_diagnostic_00415b90",
    },
    Function {
        start: 0x4268b0,
        end: 0x4268bc,
        group: "script_results",
        name: "read_script_return_value",
    },
    // Discover available title backgrounds using the base archive search policy.
    Function {
        start: 0x430240,
        end: 0x430286,
        group: "title_resources",
        name: "count_title_backgrounds",
    },
    Function {
        start: 0x430200,
        end: 0x430219,
        group: "title_resources",
        name: "format_title_background_path",
    },
    Function {
        start: 0x424170,
        end: 0x424201,
        group: "resource_lookup",
        name: "resource_exists",
    },
    Function {
        start: 0x422bd0,
        end: 0x422bfc,
        group: "resource_lookup",
        name: "pac_member_size_or_zero",
    },
    Function {
        start: 0x422b50,
        end: 0x422bc2,
        group: "resource_lookup",
        name: "find_pac_entry_for_exists",
    },
    // Source time-attack persistence: all writable handles resolve only to generated local state.
    Function {
        start: 0x430e70,
        end: 0x43100f,
        group: "ranking_initialization",
        name: "load_or_initialize_time_attack_rankings",
    },
    Function {
        start: 0x4236f0,
        end: 0x423723,
        group: "local_state_io",
        name: "open_readwrite_or_truncate_state",
    },
    Function {
        start: 0x4348c0,
        end: 0x4348cb,
        group: "ranking_initialization",
        name: "ranking_extra_data_size",
    },
    Function {
        start: 0x424060,
        end: 0x424066,
        group: "ranking_initialization",
        name: "resource_header_size",
    },
    // Original ranking writer, encryption and checked stack probing.
    Function {
        start: 0x4339d0,
        end: 0x433b58,
        group: "ranking_initialization",
        name: "write_ranking_record",
    },
    Function {
        start: 0x434950,
        end: 0x434972,
        group: "ranking_initialization",
        name: "write_ranking_extra_image",
    },
    Function {
        start: 0x424120,
        end: 0x42415e,
        group: "local_state_io",
        name: "write_image_with_header",
    },
    Function {
        start: 0x424070,
        end: 0x42411f,
        group: "local_state_io",
        name: "write_image_header",
    },
    Function {
        start: 0x45f620,
        end: 0x45f690,
        group: "random_seed",
        name: "read_random_stream",
    },
    Function {
        start: 0x460200,
        end: 0x460261,
        group: "data_transform",
        name: "encode_payload_and_sum",
    },
    // Prepare display arguments and graphics storage; no surface or mode change is accepted here.
    Function {
        start: 0x4030d0,
        end: 0x4030d6,
        group: "system_configuration",
        name: "read_display_depth_option",
    },
    Function {
        start: 0x46c6b0,
        end: 0x46c726,
        group: "window_presentation",
        name: "set_cursor_visibility_balanced",
    },
    Function {
        start: 0x40dab0,
        end: 0x40de0e,
        group: "graphics_initialization",
        name: "initialize_graphics_context",
    },
    Function {
        start: 0x40da40,
        end: 0x40daac,
        group: "graphics_initialization",
        name: "clear_graphics_object_tables",
    },
    // Source 0x412EE0: 360 sine/cosine/tangent entries, before any display API.
    Function {
        start: 0x412ee0,
        end: 0x412f34,
        group: "graphics_math",
        name: "initialize_trigonometric_tables",
    },
    Function {
        start: 0x412f40,
        end: 0x413218,
        group: "graphics_initialization",
        name: "prepare_graphics_driver",
    },
    Function {
        start: 0x412e60,
        end: 0x412ed3,
        group: "graphics_initialization",
        name: "reset_graphics_context_storage",
    },
    Function {
        start: 0x413220,
        end: 0x413418,
        group: "graphics_initialization",
        name: "create_and_configure_display_device",
    },
    Function {
        start: 0x415220,
        end: 0x415306,
        group: "graphics_initialization",
        name: "enumerate_supported_display_modes",
    },
    Function {
        start: 0x4151b0,
        end: 0x41521b,
        group: "graphics_callbacks",
        name: "collect_bounded_display_mode",
    },
    Function {
        start: 0x414460,
        end: 0x414484,
        group: "graphics_surfaces",
        name: "find_free_surface_slot",
    },
    Function {
        start: 0x40e540,
        end: 0x40e5d2,
        group: "graphics_surfaces",
        name: "replace_texture_surface_slot",
    },
    Function {
        start: 0x40e290,
        end: 0x40e53a,
        group: "graphics_surfaces",
        name: "create_selected_format_texture_surface",
    },
    Function {
        start: 0x40e230,
        end: 0x40e27a,
        group: "graphics_configuration",
        name: "set_initial_transform_matrices",
    },
    Function {
        start: 0x40e190,
        end: 0x40e228,
        group: "graphics_configuration",
        name: "set_initial_viewport",
    },
    // Reset helpers touch source counters/state only; not rendered batches.
    Function {
        start: 0x411380,
        end: 0x4113d5,
        group: "graphics_configuration",
        name: "reset_initial_render_configuration",
    },
    Function {
        start: 0x411360,
        end: 0x411374,
        group: "graphics_configuration",
        name: "reset_render_batch_counters",
    },
    Function {
        start: 0x411250,
        end: 0x41126a,
        group: "graphics_configuration",
        name: "disable_initial_stencil",
    },
    Function {
        start: 0x410f50,
        end: 0x410f5d,
        group: "graphics_configuration",
        name: "clear_first_batch_counters",
    },
    Function {
        start: 0x410fd0,
        end: 0x410fdd,
        group: "graphics_configuration",
        name: "clear_second_batch_counters",
    },
    Function {
        start: 0x40f410,
        end: 0x40f680,
        group: "graphics_configuration",
        name: "apply_initial_render_states",
    },
    Function {
        start: 0x40e5e0,
        end: 0x40e5fa,
        group: "graphics_surfaces",
        name: "create_final_graphics_scratch_texture",
    },
    Function {
        start: 0x414b00,
        end: 0x414e4e,
        group: "graphics_errors",
        name: "resolve_graphics_hresult_text",
    },
    // Required only by explicit shared-window/audio-terminal diagnostic mode.
    AUDIO_THREAD_FUNCTIONS[0],
    // Full source routine is registered; diagnostic enters only the thread-call
    // tail4182D6 and stops at418351. Buffer/codec branches remain unverified.
    Function {
        start: 0x418080,
        end: 0x418371,
        group: "audio_thread",
        name: "prepare_stream_buffer_and_create_worker",
    },
    // Source stop routine: diagnostic initially validates only the post-Stop
    // polling/CloseHandle tail4184D2. Real buffer Stop/notifications remain pending.
    Function {
        start: 0x418490,
        end: 0x41850b,
        group: "audio_thread",
        name: "stop_stream_and_close_worker",
    },
    // Audio constructor dependencies; source addresses, descriptive names only.
    Function {
        start: 0x417b80,
        end: 0x417bd2,
        group: "audio_thread",
        name: "close_stream_events",
    },
    Function {
        start: 0x417c50,
        end: 0x417f1b,
        group: "audio_stream",
        name: "refill_stream_buffer",
    },
    Function {
        start: 0x418380,
        end: 0x4183bc,
        group: "audio_thread",
        name: "play_prepared_stream",
    },
    Function {
        start: 0x4183f0,
        end: 0x418416,
        group: "audio_stream",
        name: "set_stream_volume",
    },
    Function {
        start: 0x423c00,
        end: 0x423c5f,
        group: "resource_io",
        name: "seek_resource_payload",
    },
    Function {
        start: 0x423bf0,
        end: 0x423bf8,
        group: "resource_io",
        name: "resource_length",
    },
    // Source texture callback computes channel widths and retains at most30.
    Function {
        start: 0x40efd0,
        end: 0x40f137,
        group: "graphics_callbacks",
        name: "collect_texture_pixel_format",
    },
    Function {
        start: 0x40deb0,
        end: 0x40deda,
        group: "graphics_device_selection",
        name: "enumerate_and_choose_texture_formats",
    },
    Function {
        start: 0x40df50,
        end: 0x40e188,
        group: "graphics_device_selection",
        name: "choose_texture_conversion_formats",
    },
    // Source0x40EE00 copies accepted32-byte depth formats, bounded to10.
    Function {
        start: 0x40eca0,
        end: 0x40edf7,
        group: "graphics_surfaces",
        name: "create_and_attach_depth_surface",
    },
    Function {
        start: 0x40de10,
        end: 0x40dea3,
        group: "graphics_initialization",
        name: "create_selected_direct3d_device",
    },
    Function {
        start: 0x40ee00,
        end: 0x40ee63,
        group: "graphics_callbacks",
        name: "collect_depth_buffer_format",
    },
    // Source0x40DEE0 chooses from that table using source flags/minimum bits.
    Function {
        start: 0x40dee0,
        end: 0x40df41,
        group: "graphics_device_selection",
        name: "select_depth_buffer_format",
    },
    Function {
        start: 0x40ee70,
        end: 0x40efc8,
        group: "graphics_callbacks",
        name: "collect_direct3d_device_capabilities",
    },
    Function {
        start: 0x40f310,
        end: 0x40f410,
        group: "graphics_device_selection",
        name: "select_device_for_current_display",
    },
    Function {
        start: 0x414490,
        end: 0x4144d6,
        group: "graphics_device_selection",
        name: "display_depth_capability_mask",
    },
    Function {
        start: 0x4136a0,
        end: 0x4137cf,
        group: "graphics_surfaces",
        name: "create_primary_surface",
    },
    Function {
        start: 0x413fe0,
        end: 0x413ffa,
        group: "graphics_surfaces",
        name: "set_primary_color_key",
    },
    Function {
        start: 0x413f10,
        end: 0x413fd7,
        group: "graphics_surfaces",
        name: "pack_surface_color_key",
    },
    Function {
        start: 0x4142b0,
        end: 0x414328,
        group: "graphics_surfaces",
        name: "query_surface_descriptor",
    },
    Function {
        start: 0x414520,
        end: 0x41458f,
        group: "graphics_pixel_formats",
        name: "classify_primary_pixel_format",
    },
    Function {
        start: 0x4147f0,
        end: 0x414afe,
        group: "graphics_pixel_formats",
        name: "prepare_16bit_color_masks",
    },
    Function {
        start: 0x413510,
        end: 0x413692,
        group: "graphics_surfaces",
        name: "prepare_render_buffer",
    },
    Function {
        start: 0x413a70,
        end: 0x413a85,
        group: "graphics_surfaces",
        name: "clear_indexed_surface",
    },
    Function {
        start: 0x4139f0,
        end: 0x413a6f,
        group: "graphics_surfaces",
        name: "clear_surface_black",
    },
    Function {
        start: 0x4138e0,
        end: 0x4139e4,
        group: "graphics_surfaces",
        name: "bind_primary_clipper_to_window",
    },
];
const INPUT_CALLBACK_FUNCTIONS: [Function; 2] =
    [ENGINE_CONFIG_FUNCTIONS[76], ENGINE_CONFIG_FUNCTIONS[85]];
const DEVICE_ARRAY_FUNCTIONS: [Function; 6] = [
    ENGINE_CONFIG_FUNCTIONS[51],
    ENGINE_CONFIG_FUNCTIONS[52],
    ENGINE_CONFIG_FUNCTIONS[53],
    ENGINE_CONFIG_FUNCTIONS[54],
    Function {
        start: 0x436df0,
        end: 0x436e39,
        group: "input_state",
        name: "release_device_state",
    },
    Function {
        start: 0x4703f4,
        end: 0x4703ff,
        group: "allocation_wrappers",
        name: "release_array",
    },
];
const CONDITION_FRAGMENTS: [Function; 7] = [
    Function {
        start: 0x415ec6,
        end: 0x415ec9,
        group: "cpu_condition_fragments",
        name: "signed_ge_byte_fragment",
    },
    Function {
        start: 0x438d0a,
        end: 0x438d0d,
        group: "cpu_condition_fragments",
        name: "not_equal_byte_fragment",
    },
    Function {
        start: 0x416658,
        end: 0x41665b,
        group: "cpu_condition_fragments",
        name: "signed_ge_dl_fragment",
    },
    Function {
        start: 0x4277cf,
        end: 0x4277d2,
        group: "cpu_condition_fragments",
        name: "equal_dl_fragment",
    },
    Function {
        start: 0x427a6a,
        end: 0x427a6d,
        group: "cpu_condition_fragments",
        name: "signed_le_bl_fragment",
    },
    Function {
        start: 0x427aa4,
        end: 0x427aa7,
        group: "cpu_condition_fragments",
        name: "signed_l_bl_fragment",
    },
    Function {
        start: 0x427ac1,
        end: 0x427ac4,
        group: "cpu_condition_fragments",
        name: "signed_g_bl_fragment",
    },
];
const RESOURCE_FUNCTIONS: [Function; 5] = [
    Function {
        start: 0x423990,
        end: 0x423a61,
        group: "resource_lookup",
        name: "find_pac_member",
    },
    Function {
        start: 0x4235f0,
        end: 0x423633,
        group: "resource_lookup",
        name: "strip_windows_directory",
    },
    Function {
        start: 0x423640,
        end: 0x4236bb,
        group: "resource_lookup",
        name: "uppercase_resource_name",
    },
    Function {
        start: 0x470950,
        end: 0x4709dc,
        group: "crt_strings",
        name: "compare_case_insensitive",
    },
    Function {
        start: 0x4709e0,
        end: 0x470a07,
        group: "crt_strings",
        name: "find_last_character",
    },
];
const RESOURCE_READ_FUNCTIONS: [Function; 14] = [
    RESOURCE_FUNCTIONS[0],
    RESOURCE_FUNCTIONS[1],
    RESOURCE_FUNCTIONS[2],
    RESOURCE_FUNCTIONS[3],
    RESOURCE_FUNCTIONS[4],
    Function {
        start: 0x423a70,
        end: 0x423a9c,
        group: "resource_io",
        name: "initialize_resource_descriptor",
    },
    Function {
        start: 0x423aa0,
        end: 0x423bbd,
        group: "resource_io",
        name: "resolve_loose_or_pac_resource",
    },
    Function {
        start: 0x423c60,
        end: 0x423ce4,
        group: "resource_io",
        name: "read_resource_payload",
    },
    Function {
        start: 0x422c00,
        end: 0x422d0a,
        group: "resource_io",
        name: "read_decode_pac_member",
    },
    PAC_FUNCTIONS[1],
    PAC_FUNCTIONS[2],
    PAC_FUNCTIONS[3],
    Function {
        start: 0x4703ff,
        end: 0x47040d,
        group: "allocation_wrappers",
        name: "allocate_with_handler_flag",
    },
    Function {
        start: 0x423590,
        end: 0x4235ab,
        group: "file_wrappers",
        name: "seek_file",
    },
];
const AUDIO_THREAD_FUNCTIONS: [Function; 1] = [Function {
    start: 0x417f20,
    end: 0x418072,
    group: "audio_thread",
    name: "audio_event_worker",
}];
// F4 first normal-path cut. Names describe observed source effects, not symbols.
// Includes F3 unchanged, then window positioning and eight CPU-side matrices.
const VISUAL_PREFIX_ADDITIONS: [Function; 16] = [
    Function {
        start: 0x4390e0,
        end: 0x4390ea,
        group: "startup_window",
        name: "apply_post_graphics_window_configuration",
    },
    Function {
        start: 0x438820,
        end: 0x43884e,
        group: "startup_window",
        name: "apply_configured_window_position",
    },
    Function {
        start: 0x438850,
        end: 0x438890,
        group: "startup_window",
        name: "center_or_preserve_window_position",
    },
    Function {
        start: 0x402fe0,
        end: 0x402fe6,
        group: "system_configuration",
        name: "read_second_configuration_word",
    },
    Function {
        start: 0x402ff0,
        end: 0x402ff6,
        group: "system_configuration",
        name: "read_third_configuration_word",
    },
    Function {
        start: 0x403000,
        end: 0x403006,
        group: "system_configuration",
        name: "read_fourth_configuration_word",
    },
    Function {
        start: 0x402fc0,
        end: 0x402fde,
        group: "system_configuration",
        name: "store_window_configuration_words",
    },
    Function {
        start: 0x46c400,
        end: 0x46c45c,
        group: "startup_window",
        name: "center_own_window",
    },
    Function {
        start: 0x4387a0,
        end: 0x4387c8,
        group: "startup_window",
        name: "store_current_window_position",
    },
    Function {
        start: 0x4387d0,
        end: 0x438812,
        group: "startup_window",
        name: "check_and_store_window_position",
    },
    Function {
        start: 0x412b20,
        end: 0x412b6a,
        group: "camera_setup",
        name: "initialize_eight_view_matrices",
    },
    Function {
        start: 0x412b70,
        end: 0x412c27,
        group: "camera_setup",
        name: "initialize_view_angle_table",
    },
    Function {
        start: 0x412c30,
        end: 0x412c98,
        group: "camera_setup",
        name: "find_view_angle_triplet",
    },
    Function {
        start: 0x40f680,
        end: 0x40f695,
        group: "matrix_math",
        name: "copy_identity_matrix",
    },
    Function {
        start: 0x410890,
        end: 0x4109e0,
        group: "matrix_math",
        name: "compose_integer_angle_transform",
    },
    Function {
        start: 0x410590,
        end: 0x410680,
        group: "matrix_math",
        name: "multiply_affine_matrices",
    },
];
const fn visual_prefix_functions(
) -> [Function; ENGINE_CONFIG_FUNCTIONS.len() + VISUAL_PREFIX_ADDITIONS.len()] {
    let mut functions =
        [ENGINE_CONFIG_FUNCTIONS[0]; ENGINE_CONFIG_FUNCTIONS.len() + VISUAL_PREFIX_ADDITIONS.len()];
    let mut i = 0;
    while i < ENGINE_CONFIG_FUNCTIONS.len() {
        functions[i] = ENGINE_CONFIG_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < VISUAL_PREFIX_ADDITIONS.len() {
        functions[i + j] = VISUAL_PREFIX_ADDITIONS[j];
        j += 1;
    }
    functions
}
const VISUAL_PREFIX_FUNCTIONS: [Function;
    ENGINE_CONFIG_FUNCTIONS.len() + VISUAL_PREFIX_ADDITIONS.len()] = visual_prefix_functions();
// F4 read-only image cut: stop immediately after the source IMG reader,
// before texture creation/upload. Descriptive names, not original symbols.
const IMAGE_DECODE_ADDITIONS: [Function; 3] = [
    Function {
        start: 0x46af90,
        end: 0x46afdd,
        group: "visual_resource_startup",
        name: "begin_uv_render_probe_until_image_read",
    },
    Function {
        start: 0x423fd0,
        end: 0x42405c,
        group: "image_resource",
        name: "read_versioned_image_file",
    },
    Function {
        start: 0x423ea0,
        end: 0x423f60,
        group: "image_resource",
        name: "read_image_format_dimensions_pixels",
    },
];
const fn image_decode_functions(
) -> [Function; VISUAL_PREFIX_FUNCTIONS.len() + IMAGE_DECODE_ADDITIONS.len()] {
    let mut functions =
        [VISUAL_PREFIX_FUNCTIONS[0]; VISUAL_PREFIX_FUNCTIONS.len() + IMAGE_DECODE_ADDITIONS.len()];
    let mut i = 0;
    while i < VISUAL_PREFIX_FUNCTIONS.len() {
        functions[i] = VISUAL_PREFIX_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < IMAGE_DECODE_ADDITIONS.len() {
        functions[i + j] = IMAGE_DECODE_ADDITIONS[j];
        j += 1;
    }
    functions
}
const IMAGE_DECODE_FUNCTIONS: [Function;
    VISUAL_PREFIX_FUNCTIONS.len() + IMAGE_DECODE_ADDITIONS.len()] = image_decode_functions();
// Normal startup upload cut. Failure cleanup remains an explicitly incomplete
// fragment, failing visibly if entered; no failure-path acceptance is claimed.
const TEXTURE_UPLOAD_ADDITIONS: [Function; 7] = [
    Function {
        start: 0x413420,
        end: 0x41350d,
        group: "visual_resource_startup",
        name: "create_aligned_uv_probe_surface",
    },
    Function {
        start: 0x412710,
        end: 0x412968,
        group: "image_upload",
        name: "convert_and_upload_source_image",
    },
    Function {
        start: 0x412610,
        end: 0x41270e,
        group: "image_conversion",
        name: "read_source_pixel_components",
    },
    Function {
        start: 0x4141b0,
        end: 0x414233,
        group: "texture_mapping",
        name: "lock_full_surface_for_image_copy",
    },
    Function {
        start: 0x414240,
        end: 0x4142a5,
        group: "texture_mapping",
        name: "unlock_full_surface_after_image_copy",
    },
    Function {
        start: 0x414590,
        end: 0x4147f0,
        group: "image_conversion",
        name: "prepare_16bit_channel_lookup_tables",
    },
    Function {
        start: 0x46b1c7,
        end: 0x46b1ce,
        group: "visual_resource_startup",
        name: "begin_uv_failure_cleanup_incomplete",
    },
];
const fn texture_upload_functions(
) -> [Function; IMAGE_DECODE_FUNCTIONS.len() + TEXTURE_UPLOAD_ADDITIONS.len()] {
    let mut fs =
        [IMAGE_DECODE_FUNCTIONS[0]; IMAGE_DECODE_FUNCTIONS.len() + TEXTURE_UPLOAD_ADDITIONS.len()];
    let mut i = 0;
    while i < IMAGE_DECODE_FUNCTIONS.len() {
        fs[i] = IMAGE_DECODE_FUNCTIONS[i];
        if fs[i].start == 0x46af90 {
            fs[i].end = 0x46b07b;
        }
        i += 1;
    }
    let mut j = 0;
    while j < TEXTURE_UPLOAD_ADDITIONS.len() {
        fs[i + j] = TEXTURE_UPLOAD_ADDITIONS[j];
        j += 1;
    }
    fs
}
const TEXTURE_UPLOAD_FUNCTIONS: [Function;
    IMAGE_DECODE_FUNCTIONS.len() + TEXTURE_UPLOAD_ADDITIONS.len()] = texture_upload_functions();
// CPU-side UV quads, before submission. This cut does not draw a frame.
const UV_VERTEX_ADDITIONS: [Function; 7] = [
    Function {
        start: 0x40f290,
        end: 0x40f2ea,
        group: "render_target",
        name: "bind_uv_probe_render_target",
    },
    Function {
        start: 0x46a690,
        end: 0x46ab19,
        group: "uv_vertex_preparation",
        name: "prepare_first_three_calibration_quads",
    },
    Function {
        start: 0x401ce0,
        end: 0x401d0a,
        group: "object_array",
        name: "construct_vertex_elements",
    },
    Function {
        start: 0x40d2a0,
        end: 0x40d2a3,
        group: "object_array",
        name: "vertex_element_identity_constructor",
    },
    Function {
        start: 0x410d00,
        end: 0x410d3d,
        group: "render_command_queue",
        name: "initialize_command_list",
    },
    Function {
        start: 0x410bc0,
        end: 0x410c06,
        group: "render_command_queue",
        name: "initialize_quad_command",
    },
    Function {
        start: 0x410d80,
        end: 0x410d94,
        group: "render_command_queue",
        name: "prepend_render_command",
    },
];
const fn uv_vertex_functions(
) -> [Function; TEXTURE_UPLOAD_FUNCTIONS.len() + UV_VERTEX_ADDITIONS.len()] {
    let mut fs =
        [TEXTURE_UPLOAD_FUNCTIONS[0]; TEXTURE_UPLOAD_FUNCTIONS.len() + UV_VERTEX_ADDITIONS.len()];
    let mut i = 0;
    while i < TEXTURE_UPLOAD_FUNCTIONS.len() {
        fs[i] = TEXTURE_UPLOAD_FUNCTIONS[i];
        if fs[i].start == 0x46af90 {
            fs[i].end = 0x46b0ea;
        }
        i += 1;
    }
    let mut j = 0;
    while j < UV_VERTEX_ADDITIONS.len() {
        fs[i + j] = UV_VERTEX_ADDITIONS[j];
        j += 1;
    }
    fs
}
const UV_VERTEX_FUNCTIONS: [Function; TEXTURE_UPLOAD_FUNCTIONS.len() + UV_VERTEX_ADDITIONS.len()] =
    uv_vertex_functions();
// Explicit source fragments for normal quad command3. Other dispatch kinds
// remain untranslated and fail, rather than redirecting to the quad path.
const UV_DRAW_ADDITIONS: [Function; 46] = [
    Function {start:0x411588,end:0x411791,group:"quad_command_dispatch_fragment",name:"build_indexed_triangle_command"},
    // Indexed stream volume during scene transition; stride560, cdecl wrapper
    // over the already translated4183F0. Descriptive name, not source symbol.
    Function {start:0x45c010,end:0x45c034,group:"audio_stream",name:"set_indexed_stream_volume"},
    // Queued stencil state: preserve cached/disabled paths, clear and native
    // reference/enable/compare/pass transitions, including writer restoration.
    Function {
        start: 0x411270,
        end: 0x41135d,
        group: "render_state_commands",
        name: "apply_queued_stencil_state",
    },
    Function {
        start: 0x40f1b0,
        end: 0x40f217,
        group: "render_state_commands",
        name: "clear_enabled_stencil_buffer",
    },
    // Guarded depth-only clear; original HRESULT/text handling remains compiled.
    // Full viewport, Z=1, no stencil; source name is a descriptive hypothesis.
    Function {
        start: 0x40f220,
        end: 0x40f282,
        group: "render_state_commands",
        name: "clear_enabled_depth_buffer",
    },
    Function {
        start: 0x40b020,
        end: 0x40b070,
        group: "quad_rendering",
        name: "construct_screen_quad",
    },
    Function {
        start: 0x402c50,
        end: 0x402c93,
        group: "quad_rendering",
        name: "set_quad_uv_rectangle",
    },
    Function {
        start: 0x402cd0,
        end: 0x402cf5,
        group: "quad_rendering",
        name: "set_quad_vertex_colors",
    },
    Function {
        start: 0x449080,
        end: 0x4490b9,
        group: "quad_rendering",
        name: "prepare_quad_reciprocal_depth",
    },
    Function {
        start: 0x40d320,
        end: 0x40d328,
        group: "quad_rendering",
        name: "finish_vertex_element_array",
    },
    Function {
        start: 0x410f90,
        end: 0x410fcc,
        group: "quad_rendering",
        name: "reset_render_submission_counters",
    },
    Function {
        start: 0x411030,
        end: 0x41106c,
        group: "quad_rendering",
        name: "reset_secondary_render_counters",
    },
    Function {
        start: 0x4113e0,
        end: 0x4113fc,
        group: "quad_rendering",
        name: "clear_before_command_submission",
    },
    Function {
        start: 0x410da0,
        end: 0x410db1,
        group: "quad_rendering",
        name: "begin_source_scene",
    },
    Function {
        start: 0x410dc0,
        end: 0x410dd1,
        group: "quad_rendering",
        name: "end_source_scene",
    },
    Function {
        start: 0x410ff0,
        end: 0x411007,
        group: "quad_rendering",
        name: "increment_submission_counter",
    },
    Function {
        start: 0x411070,
        end: 0x4110d4,
        group: "quad_rendering",
        name: "apply_queued_texture_and_sampler",
    },
    Function {
        start: 0x4121f0,
        end: 0x41223d,
        group: "quad_rendering",
        name: "submit_queued_indexed_quad",
    },
    Function {
        start: 0x410f80,
        end: 0x410f86,
        group: "quad_rendering",
        name: "read_submission_counter",
    },
    Function {
        start: 0x411010,
        end: 0x411016,
        group: "quad_rendering",
        name: "read_secondary_submission_counter",
    },
    Function {
        start: 0x40f140,
        end: 0x40f1a7,
        group: "quad_rendering",
        name: "clear_source_render_target",
    },
    Function {
        start: 0x410f60,
        end: 0x410f77,
        group: "quad_rendering",
        name: "increment_texture_submission_counters",
    },
    Function {
        start: 0x410de0,
        end: 0x410ecb,
        group: "quad_rendering",
        name: "apply_source_blend_mode",
    },
    Function {
        start: 0x410ef0,
        end: 0x410f4c,
        group: "quad_rendering",
        name: "apply_source_texture_filter",
    },
    Function {
        start: 0x411020,
        end: 0x411026,
        group: "quad_rendering",
        name: "read_scene_submission_counter",
    },
    Function {
        start: 0x410fe0,
        end: 0x410feb,
        group: "quad_rendering",
        name: "reset_scene_submission_counter",
    },
    Function {
        start: 0x411400,
        end: 0x41142b,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411400",
    },
    Function {
        start: 0x41142b,
        end: 0x411432,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_0041142b",
    },
    Function {
        start: 0x411432,
        end: 0x411440,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411432",
    },
    Function {
        start: 0x411440,
        end: 0x41145b,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411440",
    },
    Function {
        start: 0x41145b,
        end: 0x411463,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_0041145b",
    },
    Function {
        start: 0x411463,
        end: 0x411490,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411463",
    },
    Function {
        start: 0x411490,
        end: 0x4114b3,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411490",
    },
    Function {
        start: 0x411a2f,
        end: 0x411a55,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411a2f",
    },
    Function {
        start: 0x411a55,
        end: 0x411a58,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411a55",
    },
    Function {
        start: 0x411a58,
        end: 0x411a6d,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411a58",
    },
    Function {
        start: 0x411a6d,
        end: 0x411a7c,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411a6d",
    },
    Function {
        start: 0x411a7c,
        end: 0x411ab1,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411a7c",
    },
    Function {
        start: 0x411ab1,
        end: 0x411b2d,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411ab1",
    },
    Function {
        start: 0x411b2d,
        end: 0x411b8b,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411b2d",
    },
    Function {
        start: 0x411b8b,
        end: 0x411bb0,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411b8b",
    },
    Function {
        start: 0x411bb0,
        end: 0x411bb3,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411bb0",
    },
    Function {
        start: 0x411bb3,
        end: 0x411bc4,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411bb3",
    },
    Function {
        start: 0x411bc4,
        end: 0x411bce,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411bc4",
    },
    Function {
        start: 0x411bce,
        end: 0x411bd6,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411bce",
    },
    Function {
        start: 0x411bd6,
        end: 0x411be6,
        group: "quad_command_dispatch_fragment",
        name: "dispatch_quad_fragment_00411bd6",
    },
];
const fn uv_draw_functions() -> [Function; UV_VERTEX_FUNCTIONS.len() + UV_DRAW_ADDITIONS.len()] {
    let mut fs = [UV_VERTEX_FUNCTIONS[0]; UV_VERTEX_FUNCTIONS.len() + UV_DRAW_ADDITIONS.len()];
    let mut i = 0;
    while i < UV_VERTEX_FUNCTIONS.len() {
        fs[i] = UV_VERTEX_FUNCTIONS[i];
        if fs[i].start == 0x46a690 {
            fs[i].end = 0x46abca;
        }
        i += 1;
    }
    let mut j = 0;
    while j < UV_DRAW_ADDITIONS.len() {
        fs[i + j] = UV_DRAW_ADDITIONS[j];
        j += 1;
    }
    fs
}
const UV_DRAW_FUNCTIONS: [Function; UV_VERTEX_FUNCTIONS.len() + UV_DRAW_ADDITIONS.len()] =
    uv_draw_functions();
// Whole original UV calibration, subject to explicitly bounded GPU readbacks.
const UV_CALIBRATION_ADDITIONS: [Function; 4] = [
    Function {
        start: 0x46abd0,
        end: 0x46ac6c,
        group: "uv_calibration",
        name: "adjust_calibration_uv_bounds",
    },
    Function {
        start: 0x46ac70,
        end: 0x46ae9b,
        group: "uv_calibration",
        name: "classify_sampled_calibration_edges",
    },
    Function {
        start: 0x46aea0,
        end: 0x46aed4,
        group: "uv_calibration",
        name: "read_calibration_pixel_word",
    },
    Function {
        start: 0x46aee0,
        end: 0x46af87,
        group: "uv_calibration",
        name: "read_and_classify_rendered_calibration_surface",
    },
];
const fn uv_calibration_functions(
) -> [Function; UV_DRAW_FUNCTIONS.len() + UV_CALIBRATION_ADDITIONS.len()] {
    let mut fs = [UV_DRAW_FUNCTIONS[0]; UV_DRAW_FUNCTIONS.len() + UV_CALIBRATION_ADDITIONS.len()];
    let mut i = 0;
    while i < UV_DRAW_FUNCTIONS.len() {
        fs[i] = UV_DRAW_FUNCTIONS[i];
        if fs[i].start == 0x46af90 {
            fs[i].end = 0x46b216;
        }
        if fs[i].start == 0x46b1c7 {
            fs[i] = Function {
                start: 0x40f2f0,
                end: 0x40f305,
                group: "render_target",
                name: "restore_indexed_render_target",
            };
        }
        i += 1;
    }
    let mut j = 0;
    while j < UV_CALIBRATION_ADDITIONS.len() {
        fs[i + j] = UV_CALIBRATION_ADDITIONS[j];
        j += 1;
    }
    fs
}
const UV_CALIBRATION_FUNCTIONS: [Function;
    UV_DRAW_FUNCTIONS.len() + UV_CALIBRATION_ADDITIONS.len()] = uv_calibration_functions();
// Source GameDataTable.Fob and observed table setup helpers. Names describe
// role/scope; source addresses retained, no original symbols are claimed.
const GAME_TABLE_ADDITIONS: [Function; 8] = [
    Function {
        start: 0x44d900,
        end: 0x44dcf9,
        group: "game_data_tables",
        name: "load_and_copy_base_game_data_tables",
    },
    Function {
        start: 0x428270,
        end: 0x4282be,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_00428270",
    },
    Function {
        start: 0x429100,
        end: 0x429112,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_00429100",
    },
    Function {
        start: 0x4253c0,
        end: 0x4253dc,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_004253c0",
    },
    Function {
        start: 0x425430,
        end: 0x4254a9,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_00425430",
    },
    Function {
        start: 0x4254b0,
        end: 0x42555b,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_004254b0",
    },
    Function {
        start: 0x4253e0,
        end: 0x425422,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_004253e0",
    },
    Function {
        start: 0x4246f0,
        end: 0x424754,
        group: "fob_table_setup",
        name: "fob_table_setup_helper_004246f0",
    },
];
const fn game_tables_functions(
) -> [Function; UV_CALIBRATION_FUNCTIONS.len() + GAME_TABLE_ADDITIONS.len()] {
    let mut fs =
        [UV_CALIBRATION_FUNCTIONS[0]; UV_CALIBRATION_FUNCTIONS.len() + GAME_TABLE_ADDITIONS.len()];
    let mut i = 0;
    while i < UV_CALIBRATION_FUNCTIONS.len() {
        fs[i] = UV_CALIBRATION_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < GAME_TABLE_ADDITIONS.len() {
        fs[i + j] = GAME_TABLE_ADDITIONS[j];
        j += 1;
    }
    fs
}
const GAME_TABLE_FUNCTIONS: [Function;
    UV_CALIBRATION_FUNCTIONS.len() + GAME_TABLE_ADDITIONS.len()] = game_tables_functions();
// Original font blobs are read from the user's resource layer; no font assets
// are bundled or regenerated. Texture/glyph drawing is a later startup step.
const FONT_TABLE_ADDITIONS: [Function; 5] = [
    Function {
        start: 0x424290,
        end: 0x42429e,
        group: "resource_reader",
        name: "read_current_resource_length",
    },
    Function {
        start: 0x4350d0,
        end: 0x435145,
        group: "font_resources",
        name: "load_five_original_font_files",
    },
    Function {
        start: 0x434f00,
        end: 0x434f7b,
        group: "font_resources",
        name: "allocate_font_resource_slots",
    },
    Function {
        start: 0x434fe0,
        end: 0x43506e,
        group: "font_resources",
        name: "read_original_font_blob",
    },
    Function {
        start: 0x435070,
        end: 0x435099,
        group: "font_resources",
        name: "release_previous_font_slot",
    },
];
const fn font_table_functions(
) -> [Function; GAME_TABLE_FUNCTIONS.len() + FONT_TABLE_ADDITIONS.len()] {
    let mut fs = [GAME_TABLE_FUNCTIONS[0]; GAME_TABLE_FUNCTIONS.len() + FONT_TABLE_ADDITIONS.len()];
    let mut i = 0;
    while i < GAME_TABLE_FUNCTIONS.len() {
        fs[i] = GAME_TABLE_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < FONT_TABLE_ADDITIONS.len() {
        fs[i + j] = FONT_TABLE_ADDITIONS[j];
        j += 1;
    }
    fs
}
const FONT_TABLE_FUNCTIONS: [Function; GAME_TABLE_FUNCTIONS.len() + FONT_TABLE_ADDITIONS.len()] =
    font_table_functions();
// Original system sound setup and Fob callbacks; no fabricated sound table.
const AUDIO_BOOTSTRAP_ADDITIONS: [Function; 24] = [
    // Script opcode observed during system-sound table execution. Name inferred
    // from the checked word and branch; optional handler remains a separate call.
    Function {
        start: 0x428a70,
        end: 0x428a91,
        group: "system_sound_bootstrap",
        name: "check_sound_table_script_word",
    },
    Function {
        start: 0x42e8d0,
        end: 0x42e968,
        group: "system_sound_bootstrap",
        name: "load_effect_from_script_arguments",
    },
    Function {
        start: 0x4356e0,
        end: 0x4357fc,
        group: "system_sound_bootstrap",
        name: "initialize_system_sound_resources",
    },
    Function {
        start: 0x45c6d0,
        end: 0x45c71b,
        group: "system_sound_bootstrap",
        name: "allocate_effect_group_registry",
    },
    Function {
        start: 0x45c5e0,
        end: 0x45c6c4,
        group: "system_sound_bootstrap",
        name: "release_previous_effect_group_registry",
    },
    Function {
        start: 0x45c720,
        end: 0x45c8e4,
        group: "system_sound_bootstrap",
        name: "allocate_effect_group_voices",
    },
    Function {
        start: 0x45c8f0,
        end: 0x45c982,
        group: "system_sound_bootstrap",
        name: "allocate_effect_group_mapping",
    },
    Function {
        start: 0x45c2a0,
        end: 0x45c2c8,
        group: "system_sound_bootstrap",
        name: "load_system_effect_resource",
    },
    Function {
        start: 0x45c200,
        end: 0x45c239,
        group: "system_sound_bootstrap",
        name: "play_system_startup_effect",
    },
    Function {
        start: 0x435660,
        end: 0x4356a0,
        group: "system_sound_bootstrap",
        name: "register_system_effect_paths",
    },
    Function {
        start: 0x4356a0,
        end: 0x4356d4,
        group: "system_sound_bootstrap",
        name: "format_and_register_system_effect_path",
    },
    Function {
        start: 0x4355f0,
        end: 0x43565d,
        group: "system_sound_bootstrap",
        name: "execute_system_sound_table_fob",
    },
    Function {
        start: 0x4268c0,
        end: 0x4268d0,
        group: "system_sound_bootstrap",
        name: "register_sound_table_native_callback",
    },
    Function {
        start: 0x417740,
        end: 0x4177a0,
        group: "system_sound_bootstrap",
        name: "start_loaded_effect_buffer",
    },
    Function {
        start: 0x45bdb0,
        end: 0x45bdb6,
        group: "system_sound_bootstrap",
        name: "read_system_effect_enable_flag",
    },
    Function {
        start: 0x4242c0,
        end: 0x424305,
        group: "system_sound_bootstrap",
        name: "load_wave_from_resource_stream",
    },
    Function {
        start: 0x4174e0,
        end: 0x4175cd,
        group: "system_sound_bootstrap",
        name: "create_sound_buffer_from_wave_resource",
    },
    Function {
        start: 0x417330,
        end: 0x4173af,
        group: "system_sound_bootstrap",
        name: "release_previous_wave_slot",
    },
    Function {
        start: 0x417400,
        end: 0x4174de,
        group: "system_sound_bootstrap",
        name: "read_wave_format_and_data_chunks",
    },
    Function {
        start: 0x417240,
        end: 0x4172a4,
        group: "system_sound_bootstrap",
        name: "allocate_wave_secondary_buffer",
    },
    Function {
        start: 0x4177a0,
        end: 0x4177e8,
        group: "system_sound_bootstrap",
        name: "stop_loaded_effect_buffer",
    },
    Function {
        start: 0x417850,
        end: 0x41789d,
        group: "system_sound_bootstrap",
        name: "set_loaded_effect_volume",
    },
    Function {
        start: 0x4173b0,
        end: 0x417400,
        group: "system_sound_bootstrap",
        name: "find_wave_resource_chunk",
    },
    Function {
        start: 0x423cf0,
        end: 0x423cf8,
        group: "system_sound_bootstrap",
        name: "read_resource_stream_position",
    },
];
const fn audio_bootstrap_functions(
) -> [Function; FONT_TABLE_FUNCTIONS.len() + AUDIO_BOOTSTRAP_ADDITIONS.len()] {
    let mut fs =
        [FONT_TABLE_FUNCTIONS[0]; FONT_TABLE_FUNCTIONS.len() + AUDIO_BOOTSTRAP_ADDITIONS.len()];
    let mut i = 0;
    while i < FONT_TABLE_FUNCTIONS.len() {
        fs[i] = FONT_TABLE_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < AUDIO_BOOTSTRAP_ADDITIONS.len() {
        fs[i + j] = AUDIO_BOOTSTRAP_ADDITIONS[j];
        j += 1;
    }
    fs
}
const AUDIO_BOOTSTRAP_FUNCTIONS: [Function;
    FONT_TABLE_FUNCTIONS.len() + AUDIO_BOOTSTRAP_ADDITIONS.len()] = audio_bootstrap_functions();
// Group: startup persistence. Source 0x4305f0 reads area records only.
const fn area_record_functions() -> [Function; AUDIO_BOOTSTRAP_FUNCTIONS.len() + 1] {
    let mut fs = [AUDIO_BOOTSTRAP_FUNCTIONS[0]; AUDIO_BOOTSTRAP_FUNCTIONS.len() + 1];
    let mut i = 0;
    while i < AUDIO_BOOTSTRAP_FUNCTIONS.len() {
        fs[i] = AUDIO_BOOTSTRAP_FUNCTIONS[i];
        i += 1;
    }
    fs[i] = Function {
        start: 0x4305f0,
        end: 0x430692,
        group: "startup_persistence",
        name: "read_area_record_times",
    };
    fs
}
const AREA_RECORD_FUNCTIONS: [Function; AUDIO_BOOTSTRAP_FUNCTIONS.len() + 1] =
    area_record_functions();
// Group: initial scene data. Descriptive names inferred from data flow; source addresses retained.
const SCENE_TABLE_ADDITIONS: [Function; 6] = [
    Function {
        start: 0x431260,
        end: 0x431381,
        group: "scene_tables",
        name: "initialize_system_script_tables",
    },
    Function {
        start: 0x426940,
        end: 0x426955,
        group: "scene_tables",
        name: "retain_script_module",
    },
    Function {
        start: 0x4310a0,
        end: 0x4310f7,
        group: "scene_tables",
        name: "copy_system_script_table",
    },
    Function {
        start: 0x431120,
        end: 0x431216,
        group: "scene_tables",
        name: "initialize_script_sprite_tables",
    },
    Function {
        start: 0x4193e0,
        end: 0x4194e8,
        group: "scene_tables",
        name: "allocate_sprite_table_from_words",
    },
    Function {
        start: 0x4187e0,
        end: 0x41880c,
        group: "scene_tables",
        name: "copy_sprite_table_fields",
    },
];
const fn scene_table_functions(
) -> [Function; AREA_RECORD_FUNCTIONS.len() + SCENE_TABLE_ADDITIONS.len()] {
    let mut fs =
        [AREA_RECORD_FUNCTIONS[0]; AREA_RECORD_FUNCTIONS.len() + SCENE_TABLE_ADDITIONS.len()];
    let mut i = 0;
    while i < AREA_RECORD_FUNCTIONS.len() {
        fs[i] = AREA_RECORD_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < SCENE_TABLE_ADDITIONS.len() {
        fs[i + j] = SCENE_TABLE_ADDITIONS[j];
        j += 1;
    }
    fs
}
const SCENE_TABLE_FUNCTIONS: [Function; AREA_RECORD_FUNCTIONS.len() + SCENE_TABLE_ADDITIONS.len()] =
    scene_table_functions();
// Group: system time messages; roles inferred, original addresses retained.
const SYSTEM_MESSAGE_ADDITIONS: [Function; 16] = [
    Function {
        start: 0x40d350,
        end: 0x40d35f,
        group: "system_messages",
        name: "conditionally_reset_optional_subsystem",
    },
    Function {
        start: 0x403210,
        end: 0x403216,
        group: "system_messages",
        name: "read_optional_subsystem_flag",
    },
    Function {
        start: 0x40d330,
        end: 0x40d33f,
        group: "system_messages",
        name: "clear_optional_subsystem_state",
    },
    Function {
        start: 0x40e280,
        end: 0x40e290,
        group: "system_messages",
        name: "notify_optional_subsystem_reset",
    },
    Function {
        start: 0x432540,
        end: 0x432565,
        group: "system_messages",
        name: "initialize_startup_timer",
    },
    Function {
        start: 0x434190,
        end: 0x4341d5,
        group: "system_messages",
        name: "initialize_system_time_messages",
    },
    Function {
        start: 0x424e50,
        end: 0x424e5b,
        group: "system_messages",
        name: "clear_script_module_slot",
    },
    Function {
        start: 0x424e60,
        end: 0x424e92,
        group: "system_messages",
        name: "load_script_module_slot",
    },
    Function {
        start: 0x43b420,
        end: 0x43b430,
        group: "system_messages",
        name: "initialize_message_registry",
    },
    Function {
        start: 0x434030,
        end: 0x434102,
        group: "system_messages",
        name: "load_timed_message_entries",
    },
    Function {
        start: 0x424ea0,
        end: 0x424eb8,
        group: "system_messages",
        name: "release_script_module_slot",
    },
    Function {
        start: 0x434010,
        end: 0x43402a,
        group: "system_messages",
        name: "release_previous_message_entries",
    },
    Function {
        start: 0x46c5f0,
        end: 0x46c636,
        group: "system_messages",
        name: "convert_message_time_fields",
    },
    Function {
        start: 0x425240,
        end: 0x42529b,
        group: "system_messages",
        name: "invoke_script_function_from_arguments",
    },
    Function {
        start: 0x43b530,
        end: 0x43b56f,
        group: "system_messages",
        name: "release_message_registry_entries",
    },
    Function {
        start: 0x425100,
        end: 0x42523f,
        group: "system_messages",
        name: "format_script_argument_expression",
    },
];
const fn system_message_functions(
) -> [Function; SCENE_TABLE_FUNCTIONS.len() + SYSTEM_MESSAGE_ADDITIONS.len()] {
    let mut fs =
        [SCENE_TABLE_FUNCTIONS[0]; SCENE_TABLE_FUNCTIONS.len() + SYSTEM_MESSAGE_ADDITIONS.len()];
    let mut i = 0;
    while i < SCENE_TABLE_FUNCTIONS.len() {
        fs[i] = SCENE_TABLE_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < SYSTEM_MESSAGE_ADDITIONS.len() {
        fs[i + j] = SYSTEM_MESSAGE_ADDITIONS[j];
        j += 1;
    }
    fs
}
const SYSTEM_MESSAGE_FUNCTIONS: [Function;
    SCENE_TABLE_FUNCTIONS.len() + SYSTEM_MESSAGE_ADDITIONS.len()] = system_message_functions();
// Initial scene8 (logos/warnings). Inferred descriptive roles; no scene ID patch.
const INTRO_INIT_ADDITIONS: [Function; 48] = [
    Function {
        start: 0x45ff20,
        end: 0x45ff46,
        group: "intro_animation",
        name: "set_animation_endpoint",
    },
    Function {
        start: 0x46c460,
        end: 0x46c579,
        group: "intro_clock",
        name: "clock_helper_0046c460",
    },
    Function {
        start: 0x46c6a0,
        end: 0x46c6ab,
        group: "intro_clock",
        name: "clock_helper_0046c6a0",
    },
    Function {
        start: 0x46c670,
        end: 0x46c67b,
        group: "intro_clock",
        name: "clock_helper_0046c670",
    },
    Function {
        start: 0x46c680,
        end: 0x46c689,
        group: "intro_clock",
        name: "clock_helper_0046c680",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45c4c0,
        end: 0x45c4d7,
        group: "intro_dependencies",
        name: "helper_0045c4c0",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x417be0,
        end: 0x417c40,
        group: "intro_dependencies",
        name: "helper_00417be0",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45e920,
        end: 0x45e959,
        group: "intro_dependencies",
        name: "helper_0045e920",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45ea60,
        end: 0x45ea7a,
        group: "intro_dependencies",
        name: "helper_0045ea60",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45ed00,
        end: 0x45ed62,
        group: "intro_dependencies",
        name: "helper_0045ed00",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45ed70,
        end: 0x45eeaf,
        group: "intro_dependencies",
        name: "helper_0045ed70",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45eab0,
        end: 0x45eac4,
        group: "intro_dependencies",
        name: "helper_0045eab0",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45ea80,
        end: 0x45ea88,
        group: "intro_dependencies",
        name: "helper_0045ea80",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45eb50,
        end: 0x45eb64,
        group: "intro_dependencies",
        name: "helper_0045eb50",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45eb30,
        end: 0x45eb44,
        group: "intro_dependencies",
        name: "helper_0045eb30",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45c320,
        end: 0x45c382,
        group: "intro_dependencies",
        name: "helper_0045c320",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x417930,
        end: 0x41796b,
        group: "intro_dependencies",
        name: "helper_00417930",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45e8e0,
        end: 0x45e8f0,
        group: "intro_dependencies",
        name: "helper_0045e8e0",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x437720,
        end: 0x43772e,
        group: "intro_dependencies",
        name: "helper_00437720",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x45ea40,
        end: 0x45ea52,
        group: "intro_dependencies",
        name: "helper_0045ea40",
    },
    // Associated audio/input helper; role not asserted beyond reviewed call edges.
    Function {
        start: 0x417900,
        end: 0x417923,
        group: "intro_dependencies",
        name: "helper_00417900",
    },
    Function {
        start: 0x439220,
        end: 0x4393da,
        group: "intro_scene",
        name: "initialize_selected_scene",
    },
    Function {
        start: 0x4023c0,
        end: 0x4023e4,
        group: "intro_scene",
        name: "prepare_intro_scene",
    },
    Function {
        start: 0x402490,
        end: 0x40257a,
        group: "intro_scene",
        name: "load_intro_images",
    },
    Function {
        start: 0x4325e0,
        end: 0x4325ff,
        group: "intro_scene",
        name: "reset_scene_timers",
    },
    Function {
        start: 0x4672e0,
        end: 0x4672f5,
        group: "intro_scene",
        name: "reset_intro_control_state",
    },
    Function {
        start: 0x4023b0,
        end: 0x4023bf,
        group: "intro_scene",
        name: "reset_intro_and_select_mode",
    },
    Function {
        start: 0x402380,
        end: 0x4023a8,
        group: "intro_scene",
        name: "select_intro_mode",
    },
    Function {
        start: 0x402370,
        end: 0x402379,
        group: "intro_scene",
        name: "select_default_intro_animation",
    },
    Function {
        start: 0x402360,
        end: 0x402369,
        group: "intro_scene",
        name: "select_alternate_intro_animation",
    },
    Function {
        start: 0x401dd0,
        end: 0x401df9,
        group: "intro_scene",
        name: "clear_intro_animation_slots",
    },
    Function {
        start: 0x435940,
        end: 0x435954,
        group: "intro_scene",
        name: "stop_previous_scene_audio",
    },
    Function {
        start: 0x4332b0,
        end: 0x4332c5,
        group: "intro_scene",
        name: "reset_scene_input_transitions",
    },
    Function {
        start: 0x4332d0,
        end: 0x4332e0,
        group: "intro_scene",
        name: "settle_scene_input_transitions",
    },
    Function {
        start: 0x403170,
        end: 0x40317f,
        group: "intro_scene",
        name: "get_intro_texture_format",
    },
    Function {
        start: 0x46b330,
        end: 0x46b437,
        group: "intro_scene",
        name: "load_scene_texture_resource",
    },
    Function {
        start: 0x46b2d0,
        end: 0x46b32e,
        group: "intro_scene",
        name: "prepare_scene_image_descriptor",
    },
    Function {
        start: 0x4023f0,
        end: 0x40248c,
        group: "intro_scene",
        name: "load_optional_intro_images",
    },
    Function {
        start: 0x45fee0,
        end: 0x45ff0e,
        group: "intro_scene",
        name: "clear_animation_state",
    },
    Function {
        start: 0x45c5a0,
        end: 0x45c5bd,
        group: "intro_scene",
        name: "stop_system_effect_groups",
    },
    Function {
        start: 0x45be20,
        end: 0x45be67,
        group: "intro_scene",
        name: "stop_previous_music_channel",
    },
    Function {
        start: 0x402310,
        end: 0x402354,
        group: "intro_scene",
        name: "query_intro_mode_override",
    },
    Function {
        start: 0x46b220,
        end: 0x46b2c3,
        group: "intro_scene",
        name: "prepare_scene_image_geometry",
    },
    Function {
        start: 0x4030e0,
        end: 0x4030f6,
        group: "intro_scene",
        name: "lookup_scene_texture_format",
    },
    Function {
        start: 0x433270,
        end: 0x4332b0,
        group: "intro_scene",
        name: "reset_player_input_buffers",
    },
    Function {
        start: 0x4332e0,
        end: 0x433376,
        group: "intro_scene",
        name: "advance_player_input_buffers",
    },
    Function {
        start: 0x401e00,
        end: 0x401ea0,
        group: "intro_scene",
        name: "set_intro_animation_mode",
    },
    Function {
        start: 0x402160,
        end: 0x40225c,
        group: "intro_scene",
        name: "set_intro_animation_phase",
    },
];
const fn intro_init_functions(
) -> [Function; SYSTEM_MESSAGE_FUNCTIONS.len() + INTRO_INIT_ADDITIONS.len()] {
    let mut fs =
        [SYSTEM_MESSAGE_FUNCTIONS[0]; SYSTEM_MESSAGE_FUNCTIONS.len() + INTRO_INIT_ADDITIONS.len()];
    let mut i = 0;
    while i < SYSTEM_MESSAGE_FUNCTIONS.len() {
        fs[i] = SYSTEM_MESSAGE_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < INTRO_INIT_ADDITIONS.len() {
        fs[i + j] = INTRO_INIT_ADDITIONS[j];
        j += 1;
    }
    fs
}
const INTRO_INIT_FUNCTIONS: [Function;
    SYSTEM_MESSAGE_FUNCTIONS.len() + INTRO_INIT_ADDITIONS.len()] = intro_init_functions();
// Scene8 first-frame call graph. Roles inferred by association only; addresses are original.
const INTRO_FRAME_ADDITIONS: [Function; 85] = [
    Function {
        start: 0x411791,
        end: 0x4117a2,
        group: "intro_render_command",
        name: "observed_command_fragment_00411791",
    },
    Function {
        start: 0x4117a2,
        end: 0x4117cd,
        group: "intro_render_command",
        name: "observed_command_fragment_004117a2",
    },
    Function {
        start: 0x4117cd,
        end: 0x4117d9,
        group: "intro_render_command",
        name: "observed_command_fragment_004117cd",
    },
    Function {
        start: 0x4117d9,
        end: 0x4117e4,
        group: "intro_render_command",
        name: "observed_command_fragment_004117d9",
    },
    Function {
        start: 0x4117e4,
        end: 0x4117f8,
        group: "intro_render_command",
        name: "observed_command_fragment_004117e4",
    },
    Function {
        start: 0x4117f8,
        end: 0x411865,
        group: "intro_render_command",
        name: "observed_command_fragment_004117f8",
    },
    Function {
        start: 0x411865,
        end: 0x411871,
        group: "intro_render_command",
        name: "observed_command_fragment_00411865",
    },
    Function {
        start: 0x411871,
        end: 0x41187c,
        group: "intro_render_command",
        name: "observed_command_fragment_00411871",
    },
    Function {
        start: 0x41187c,
        end: 0x411890,
        group: "intro_render_command",
        name: "observed_command_fragment_0041187c",
    },
    Function {
        start: 0x411890,
        end: 0x4118fe,
        group: "intro_render_command",
        name: "observed_command_fragment_00411890",
    },
    Function {
        start: 0x4118fe,
        end: 0x41190a,
        group: "intro_render_command",
        name: "observed_command_fragment_004118fe",
    },
    Function {
        start: 0x41190a,
        end: 0x411915,
        group: "intro_render_command",
        name: "observed_command_fragment_0041190a",
    },
    Function {
        start: 0x411915,
        end: 0x411929,
        group: "intro_render_command",
        name: "observed_command_fragment_00411915",
    },
    Function {
        start: 0x411929,
        end: 0x411996,
        group: "intro_render_command",
        name: "observed_command_fragment_00411929",
    },
    Function {
        start: 0x411996,
        end: 0x4119a2,
        group: "intro_render_command",
        name: "observed_command_fragment_00411996",
    },
    Function {
        start: 0x4119a2,
        end: 0x4119ad,
        group: "intro_render_command",
        name: "observed_command_fragment_004119a2",
    },
    Function {
        start: 0x4119ad,
        end: 0x4119c1,
        group: "intro_render_command",
        name: "observed_command_fragment_004119ad",
    },
    Function {
        start: 0x4119c1,
        end: 0x411a28,
        group: "intro_render_command",
        name: "observed_command_fragment_004119c1",
    },
    Function {
        start: 0x411a28,
        end: 0x411a2f,
        group: "intro_render_command",
        name: "observed_command_fragment_00411a28",
    },
    Function {
        start: 0x47010c,
        end: 0x470133,
        group: "numeric_conversion",
        name: "source_crt_truncate_to_i64",
    },
    Function {
        start: 0x40d360,
        end: 0x40d382,
        group: "intro_frame",
        name: "advance_optional_subsystem_reset",
    },
    Function {
        start: 0x402070,
        end: 0x402140,
        group: "intro_frame",
        name: "alternate_intro_update_00402070",
    },
    Function {
        start: 0x402280,
        end: 0x40230b,
        group: "intro_frame",
        name: "alternate_intro_update_00402280",
    },
    Function {
        start: 0x401f30,
        end: 0x402048,
        group: "intro_frame",
        name: "alternate_intro_update_00401f30",
    },
    Function {
        start: 0x4370d0,
        end: 0x43724d,
        group: "intro_frame",
        name: "frame_helper_004370d0",
    },
    Function {
        start: 0x4168f0,
        end: 0x416a00,
        group: "intro_frame",
        name: "frame_helper_004168f0",
    },
    Function {
        start: 0x416670,
        end: 0x416682,
        group: "intro_frame",
        name: "frame_helper_00416670",
    },
    Function {
        start: 0x439b20,
        end: 0x439b5e,
        group: "intro_frame",
        name: "frame_helper_00439b20",
    },
    Function {
        start: 0x4394e0,
        end: 0x439a90,
        group: "intro_frame",
        name: "frame_helper_004394e0",
    },
    Function {
        start: 0x432520,
        end: 0x43253e,
        group: "intro_frame",
        name: "frame_helper_00432520",
    },
    Function {
        start: 0x434480,
        end: 0x43453f,
        group: "intro_frame",
        name: "frame_helper_00434480",
    },
    Function {
        start: 0x45ccb0,
        end: 0x45cd0e,
        group: "intro_frame",
        name: "frame_helper_0045ccb0",
    },
    Function {
        start: 0x4025f0,
        end: 0x40263f,
        group: "intro_frame",
        name: "frame_helper_004025f0",
    },
    Function {
        start: 0x401eb0,
        end: 0x401f21,
        group: "intro_frame",
        name: "frame_helper_00401eb0",
    },
    Function {
        start: 0x402c10,
        end: 0x402c4c,
        group: "intro_frame",
        name: "frame_helper_00402c10",
    },
    Function {
        start: 0x40d3a0,
        end: 0x40d3e9,
        group: "intro_frame",
        name: "frame_helper_0040d3a0",
    },
    Function {
        start: 0x40d3f0,
        end: 0x40d407,
        group: "intro_frame",
        name: "frame_helper_0040d3f0",
    },
    Function {
        start: 0x40d390,
        end: 0x40d399,
        group: "intro_frame",
        name: "frame_helper_0040d390",
    },
    Function {
        start: 0x402640,
        end: 0x4027a9,
        group: "intro_frame",
        name: "frame_helper_00402640",
    },
    Function {
        start: 0x467480,
        end: 0x467516,
        group: "intro_frame",
        name: "frame_helper_00467480",
    },
    Function {
        start: 0x469e70,
        end: 0x469ecb,
        group: "intro_frame",
        name: "frame_helper_00469e70",
    },
    Function {
        start: 0x416a00,
        end: 0x416a1f,
        group: "intro_frame",
        name: "frame_helper_00416a00",
    },
    Function {
        start: 0x439180,
        end: 0x439217,
        group: "intro_frame",
        name: "frame_helper_00439180",
    },
    Function {
        start: 0x4342b0,
        end: 0x4342be,
        group: "intro_frame",
        name: "frame_helper_004342b0",
    },
    Function {
        start: 0x43b980,
        end: 0x43b9b6,
        group: "intro_frame",
        name: "frame_helper_0043b980",
    },
    Function {
        start: 0x434390,
        end: 0x43447b,
        group: "intro_frame",
        name: "frame_helper_00434390",
    },
    Function {
        start: 0x45ca90,
        end: 0x45cbaa,
        group: "intro_frame",
        name: "frame_helper_0045ca90",
    },
    Function {
        start: 0x45fae0,
        end: 0x45fb0f,
        group: "intro_frame",
        name: "frame_helper_0045fae0",
    },
    Function {
        start: 0x45c410,
        end: 0x45c453,
        group: "intro_frame",
        name: "frame_helper_0045c410",
    },
    Function {
        start: 0x45f6d0,
        end: 0x45f6e4,
        group: "intro_frame",
        name: "frame_helper_0045f6d0",
    },
    Function {
        start: 0x467440,
        end: 0x46747f,
        group: "intro_frame",
        name: "frame_helper_00467440",
    },
    Function {
        start: 0x45ff80,
        end: 0x45ffd5,
        group: "intro_frame",
        name: "frame_helper_0045ff80",
    },
    Function {
        start: 0x4331a0,
        end: 0x4331a6,
        group: "intro_frame",
        name: "frame_helper_004331a0",
    },
    Function {
        start: 0x45ff10,
        end: 0x45ff1d,
        group: "intro_frame",
        name: "frame_helper_0045ff10",
    },
    Function {
        start: 0x402a30,
        end: 0x402c01,
        group: "intro_frame",
        name: "frame_helper_00402a30",
    },
    Function {
        start: 0x4027b0,
        end: 0x402a23,
        group: "intro_frame",
        name: "frame_helper_004027b0",
    },
    Function {
        start: 0x410d40,
        end: 0x410d80,
        group: "intro_frame",
        name: "frame_helper_00410d40",
    },
    Function {
        start: 0x413a90,
        end: 0x413f0c,
        group: "intro_frame",
        name: "frame_helper_00413a90",
    },
    Function {
        start: 0x40d490,
        end: 0x40d4d8,
        group: "intro_frame",
        name: "frame_helper_0040d490",
    },
    Function {
        start: 0x40d430,
        end: 0x40d44d,
        group: "intro_frame",
        name: "frame_helper_0040d430",
    },
    Function {
        start: 0x40d530,
        end: 0x40d572,
        group: "intro_frame",
        name: "frame_helper_0040d530",
    },
    Function {
        start: 0x439410,
        end: 0x4394a2,
        group: "intro_frame",
        name: "frame_helper_00439410",
    },
    Function {
        start: 0x439080,
        end: 0x4390ae,
        group: "intro_frame",
        name: "frame_helper_00439080",
    },
    Function {
        start: 0x4390f0,
        end: 0x43917b,
        group: "intro_frame",
        name: "frame_helper_004390f0",
    },
    Function {
        start: 0x402fa0,
        end: 0x402faa,
        group: "intro_frame",
        name: "frame_helper_00402fa0",
    },
    Function {
        start: 0x4390b0,
        end: 0x4390d3,
        group: "intro_frame",
        name: "frame_helper_004390b0",
    },
    Function {
        start: 0x45c180,
        end: 0x45c1da,
        group: "intro_frame",
        name: "frame_helper_0045c180",
    },
    Function {
        start: 0x45c1e0,
        end: 0x45c1ee,
        group: "intro_frame",
        name: "frame_helper_0045c1e0",
    },
    Function {
        start: 0x45fb10,
        end: 0x45fbbf,
        group: "intro_frame",
        name: "frame_helper_0045fb10",
    },
    Function {
        start: 0x45fbe0,
        end: 0x45fc4b,
        group: "intro_frame",
        name: "frame_helper_0045fbe0",
    },
    Function {
        start: 0x45c3a0,
        end: 0x45c3f6,
        group: "intro_frame",
        name: "frame_helper_0045c3a0",
    },
    Function {
        start: 0x402d00,
        end: 0x402e2b,
        group: "intro_frame",
        name: "frame_helper_00402d00",
    },
    Function {
        start: 0x402ca0,
        end: 0x402cd0,
        group: "intro_frame",
        name: "frame_helper_00402ca0",
    },
    Function {
        start: 0x40d5c0,
        end: 0x40d5fa,
        group: "intro_frame",
        name: "frame_helper_0040d5c0",
    },
    Function {
        start: 0x410b80,
        end: 0x410bc0,
        group: "intro_frame",
        name: "frame_helper_00410b80",
    },
    Function {
        start: 0x434130,
        end: 0x434182,
        group: "intro_frame",
        name: "frame_helper_00434130",
    },
    Function {
        start: 0x4493a0,
        end: 0x4493a6,
        group: "intro_frame",
        name: "frame_helper_004493a0",
    },
    Function {
        start: 0x438730,
        end: 0x438768,
        group: "intro_frame",
        name: "frame_helper_00438730",
    },
    Function {
        start: 0x439020,
        end: 0x43907a,
        group: "intro_frame",
        name: "frame_helper_00439020",
    },
    Function {
        start: 0x4175d0,
        end: 0x4176f9,
        group: "intro_frame",
        name: "frame_helper_004175d0",
    },
    Function {
        start: 0x417700,
        end: 0x41773d,
        group: "intro_frame",
        name: "frame_helper_00417700",
    },
    Function {
        start: 0x410cc0,
        end: 0x410cd2,
        group: "intro_frame",
        name: "frame_helper_00410cc0",
    },
    Function {
        start: 0x426960,
        end: 0x426975,
        group: "intro_frame",
        name: "frame_helper_00426960",
    },
    Function {
        start: 0x403010,
        end: 0x403029,
        group: "intro_frame",
        name: "frame_helper_00403010",
    },
    Function {
        start: 0x438f20,
        end: 0x43901c,
        group: "intro_frame",
        name: "frame_helper_00438f20",
    },
];
const fn intro_frame_functions(
) -> [Function; INTRO_INIT_FUNCTIONS.len() + INTRO_FRAME_ADDITIONS.len()] {
    let mut fs =
        [INTRO_INIT_FUNCTIONS[0]; INTRO_INIT_FUNCTIONS.len() + INTRO_FRAME_ADDITIONS.len()];
    let mut i = 0;
    while i < INTRO_INIT_FUNCTIONS.len() {
        fs[i] = INTRO_INIT_FUNCTIONS[i];
        i += 1;
    }
    let mut j = 0;
    while j < INTRO_FRAME_ADDITIONS.len() {
        fs[i + j] = INTRO_FRAME_ADDITIONS[j];
        j += 1;
    }
    fs
}
const INTRO_FRAME_FUNCTIONS: [Function; INTRO_INIT_FUNCTIONS.len() + INTRO_FRAME_ADDITIONS.len()] =
    intro_frame_functions();
// Title-stage entry points, source addresses verified against the identified base.
// Names describe observed roles; no original symbols or whole-game coverage claimed.
const TITLE_FRAME_ADDITIONS: [Function; 77] = [
    // Shared source title teardown before Start Game and View Ranking.
    Function {start:0x46bb30,end:0x46bb7e,group:"title_release",name:"release_title_scene"},
    Function {start:0x46b570,end:0x46b58a,group:"title_release",name:"release_title_background"},
    // Source40EB67 stores this callback;40EB94 calls it while rasterizing title text.
    Function {start:0x40ec60,end:0x40ec97,group:"font_raster",name:"classify_text_terminator_and_advance_crlf"},
    // Source WM_MOVE path exposed by scaling the native window.
    Function {start:0x415e60,end:0x415e66,group:"window_notifications",name:"read_input_window_handle"},
    Function {start:0x46c370,end:0x46c3f8,group:"window_notifications",name:"align_auxiliary_window_and_restore_foreground"},
    Function {start:0x4177f0,end:0x417845,group:"title_sound",name:"query_sound_playback_status"},
    // Menu source bodies; controls/scene transitions remain source-driven.
    Function {start:0x46c040,end:0x46c07c,group:"title_menu",name:"move_title_cursor"},
    Function {start:0x46c080,end:0x46c141,group:"title_menu",name:"handle_title_menu_selection"},
    Function {start:0x46c170,end:0x46c1c4,group:"title_menu",name:"update_title_attract_timer"},
    Function {start:0x46c1d0,end:0x46c1ea,group:"title_menu",name:"advance_title_exit_fade"},
    Function {start:0x46c1f0,end:0x46c1fe,group:"title_menu",name:"query_title_exit_fade"},
    Function {start:0x46b440,end:0x46b467,group:"title_menu",name:"query_title_sound_completion"},
    Function {start:0x404900,end:0x40490a,group:"title_menu",name:"store_game_start_mode"},
    Function {start:0x435840,end:0x43584f,group:"title_menu",name:"play_menu_confirm_sound"},
    Function {start:0x435860,end:0x43586f,group:"title_menu",name:"play_menu_cursor_sound"},
    Function {start:0x467420,end:0x467429,group:"title_menu",name:"start_title_exit_fade"},
    Function {start:0x45c240,end:0x45c258,group:"title_menu",name:"query_system_sound_state"},
    Function {start:0x451310,end:0x45131a,group:"title_menu",name:"store_ranking_mode"},
    Function {start:0x473d78,end:0x473e43,group:"title_menu",name:"lowercase_path_character"},
    // Source movie-loop message pump: Peek/Translate/Dispatch, including WM_QUIT.
    Function {start:0x46c730,end:0x46c76f,group:"opening_messages",name:"pump_movie_messages"},
    // Source movie scene/control; native playback uses explicit RBOMOVIE boundaries.
    Function {start:0x438560,end:0x43866b,group:"opening_scene",name:"configure_opening"},
    Function {start:0x438670,end:0x4386ae,group:"opening_scene",name:"release_opening"},
    Function {start:0x4386b0,end:0x438703,group:"opening_scene",name:"update_opening"},
    Function {start:0x44c0e0,end:0x44c0ea,group:"opening_scene",name:"store_movie_mode"},
    Function {start:0x44c890,end:0x44c8ab,group:"opening_scene",name:"store_movie_window"},
    Function {start:0x44c8d0,end:0x44c8e1,group:"opening_scene",name:"copy_movie_filename"},
    Function {start:0x44c930,end:0x44c978,group:"opening_scene",name:"store_movie_rectangle"},
    Function {start:0x44c8c0,end:0x44c8c6,group:"opening_scene",name:"read_movie_active"},
    Function {start:0x44c530,end:0x44c5ad,group:"opening_scene",name:"rewind_movie_before_release"},
    Function {start:0x45ff50,end:0x45ff76,group:"fader_control",name:"set_fader_exit_mode"},
    Function {start:0x402580,end:0x4025ed,group:"scene_release",name:"release_intro_resources"},
    Function {start:0x46b900,end:0x46bb25,group:"title_scene",name:"initialize_title_resources"},
    Function {start:0x46c200,end:0x46c31c,group:"title_scene",name:"update_title_state"},
    Function {start:0x46c330,end:0x46c36c,group:"title_scene",name:"draw_title_state"},
    Function {start:0x46b740,end:0x46b7c5,group:"title_scene",name:"title_transition_resource_search"},
    Function {start:0x467310,end:0x467316,group:"intro_fader_control",name:"read_global_fader_mode"},
    Function {start:0x467380,end:0x467394,group:"intro_fader_control",name:"is_global_fader_at_endpoint"},
    Function {start:0x4673e0,end:0x4673fb,group:"intro_fader_control",name:"start_global_fade_out"},
    Function {start:0x4673a0,end:0x4673da,group:"intro_fader_control",name:"configure_global_fader"},
    Function {start:0x467370,end:0x46737a,group:"intro_fader_control",name:"set_global_fader_blend"},
    Function {start:0x467320,end:0x46733e,group:"intro_fader_control",name:"set_global_fader_color"},
    Function {start:0x467340,end:0x46736d,group:"intro_fader_control",name:"set_global_fader_range"},
    Function {start:0x467300,end:0x46730a,group:"intro_fader_control",name:"set_global_fader_mode"},
    Function {start:0x46b820,end:0x46b82a,group:"intro_fader_control",name:"store_title_entry_mode"},
    Function {start:0x4110e0,end:0x411242,group:"render_state_commands",name:"apply_queued_depth_and_alpha_test"},
    Function {start:0x45fc90,end:0x45fcbe,group:"scene_transition",name:"update_elapsed_timer"},
    Function {start:0x432570,end:0x43258c,group:"scene_transition",name:"update_scene_timer"},
    Function {start:0x46b8a0,end:0x46b8ff,group:"title_scene",name:"initialize_title_state"},
    Function {start:0x46b7d0,end:0x46b7f4,group:"title_scene",name:"count_title_menu_entries"},
    Function {start:0x46b800,end:0x46b814,group:"title_scene",name:"reset_title_input"},
    Function {start:0x45e8f0,end:0x45e914,group:"title_input",name:"reset_input_auxiliary_list"},
    Function {start:0x46b6d0,end:0x46b737,group:"title_scene",name:"search_title_replays"},
    Function {start:0x46b470,end:0x46b48c,group:"title_scene",name:"reset_title_animation"},
    Function {start:0x430290,end:0x43029c,group:"title_scene",name:"choose_title_background"},
    Function {start:0x430220,end:0x43023b,group:"title_scene",name:"select_random_background_path"},
    Function {start:0x46b490,end:0x46b4c7,group:"title_scene",name:"set_title_animation_period"},
    Function {start:0x46b830,end:0x46b899,group:"title_scene",name:"initialize_title_fade"},
    Function {start:0x40d340,end:0x40d350,group:"render_commands",name:"clear_render_target_if_enabled"},
    Function {start:0x403220,end:0x403226,group:"render_commands",name:"read_render_clear_mode"},
    Function {start:0x4350a0,end:0x4350ae,group:"font_metrics",name:"read_font_payload"},
    Function {start:0x4350b0,end:0x4350c0,group:"font_metrics",name:"read_font_cell_width"},
    Function {start:0x4350c0,end:0x4350d0,group:"font_metrics",name:"read_font_cell_height"},
    Function {start:0x40e850,end:0x40ec51,group:"font_raster",name:"rasterize_text_into_surface"},
    Function {start:0x40e760,end:0x40e846,group:"font_raster",name:"sample_character_pixel"},
    Function {start:0x40e6d0,end:0x40e75a,group:"font_raster",name:"read_packed_glyph_pixel"},
    Function {start:0x46b510,end:0x46b565,group:"title_scene",name:"load_title_background"},
    Function {start:0x4302a0,end:0x4302a6,group:"title_scene",name:"read_title_background_path"},
    Function {start:0x46b4d0,end:0x46b50f,group:"title_scene",name:"advance_title_background_scroll"},
    Function {start:0x46bb80,end:0x46bb89,group:"title_scene",name:"flush_title_layer"},
    Function {start:0x46bb90,end:0x46c03a,group:"title_scene",name:"draw_title_layers"},
    Function {start:0x40a920,end:0x40a93c,group:"render_commands",name:"set_vertex_reciprocal_w"},
    Function {start:0x469620,end:0x46963b,group:"title_scene",name:"scale_title_coordinate"},
    Function {start:0x46b590,end:0x46b6cb,group:"title_scene",name:"draw_scrolling_title_background"},
    Function {start:0x433e80,end:0x433e8a,group:"title_input",name:"set_replay_search_flag"},
    Function {start:0x4334f0,end:0x4334fa,group:"title_input",name:"set_replay_search_mode"},
    Function {start:0x433510,end:0x433539,group:"title_input",name:"copy_replay_search_path"},
    Function {start:0x433580,end:0x4336b8,group:"title_input",name:"load_replay_header"},
];
const fn title_frame_functions()->[Function;INTRO_FRAME_FUNCTIONS.len()+TITLE_FRAME_ADDITIONS.len()] {
    let mut fs=[INTRO_FRAME_FUNCTIONS[0];INTRO_FRAME_FUNCTIONS.len()+TITLE_FRAME_ADDITIONS.len()];
    let mut i=0;while i<INTRO_FRAME_FUNCTIONS.len(){fs[i]=INTRO_FRAME_FUNCTIONS[i];i+=1;}
    let mut j=0;while j<TITLE_FRAME_ADDITIONS.len(){fs[i+j]=TITLE_FRAME_ADDITIONS[j];j+=1;}
    fs
}
const TITLE_FRAME_FUNCTIONS:[Function;INTRO_FRAME_FUNCTIONS.len()+TITLE_FRAME_ADDITIONS.len()]=title_frame_functions();
// Static reachability metadata only. Source instruction bodies stay in ignored out/.
const START_SCENE_ADDITIONS: &[Function] = include!("start_scene_ranges.rs");
// FOB interpreter cases reached by Start Game; no fallback for missing script handlers.
const START_SCRIPT_ADDITIONS: &[Function] = include!("start_script_ranges.rs");
pub enum InitProfile {
    Application,
    PacDirectory,
    WindowProcedure,
    ApplicationWindow,
    WindowLifecycle,
    TimerGates,
    CalendarSeed,
    PreEngine,
    EnginePrefix,
    SystemData,
    EngineSystem,
    EngineConfig,
    VisualPrefix,
    ImageDecode,
    TextureUpload,
    UvVertices,
    UvDraw,
    UvCalibration,
    UvReadback,
    GameTables,
    FontTables,
    AudioBootstrap,
    AreaRecords,
    SceneTables,
    SystemMessages,
    PreScene,
    IntroInit,
    IntroFrame,
    TitleFrame,
    DeviceArrays,
    ConditionFragments,
    InputCallback,
    ResourceLookup,
    ResourceRead,
    AudioThread,
}
impl InitProfile {
    fn name(&self) -> &'static str {
        match self {
            Self::Application => "application-prefix",
            Self::PacDirectory => "pac-directory",
            Self::WindowProcedure => "window-procedure",
            Self::ApplicationWindow => "application-window",
            Self::WindowLifecycle => "window-lifecycle",
            Self::TimerGates => "timer-gates",
            Self::CalendarSeed => "calendar-seed",
            Self::PreEngine => "pre-engine",
            Self::EnginePrefix => "engine-prefix",
            Self::SystemData => "system-data",
            Self::EngineSystem => "engine-system",
            Self::EngineConfig => "engine-config",
            Self::VisualPrefix => "visual-prefix",
            Self::ImageDecode => "image-decode",
            Self::TextureUpload => "texture-upload",
            Self::UvVertices => "uv-vertices",
            Self::UvDraw => "uv-draw",
            Self::UvCalibration => "uv-calibration",
            Self::UvReadback => "uv-readback",
            Self::GameTables => "game-tables",
            Self::FontTables => "font-tables",
            Self::AudioBootstrap => "audio-bootstrap",
            Self::AreaRecords => "area-records",
            Self::SceneTables => "scene-tables",
            Self::SystemMessages => "system-messages",
            Self::PreScene => "pre-scene",
            Self::IntroInit => "intro-init",
            Self::IntroFrame => "intro-frame",
            Self::TitleFrame => "title-frame",
            Self::DeviceArrays => "device-arrays",
            Self::ConditionFragments => "condition-fragments",
            Self::InputCallback => "input-callback",
            Self::ResourceLookup => "resource-lookup",
            Self::ResourceRead => "resource-read",
            Self::AudioThread => "audio-thread",
        }
    }
    fn entry(&self) -> u32 {
        match self {
            Self::Application => ENTRY,
            Self::PacDirectory => 0x4229E0,
            Self::WindowProcedure => 0x46DD70,
            Self::ApplicationWindow => ENTRY,
            Self::WindowLifecycle => ENTRY,
            Self::TimerGates => 0x45f720,
            Self::CalendarSeed => 0x46dbb0,
            Self::PreEngine => ENTRY,
            Self::EnginePrefix => ENTRY,
            Self::SystemData => 0x4318b0,
            Self::EngineSystem => ENTRY,
            Self::EngineConfig => ENTRY,
            Self::VisualPrefix => ENTRY,
            Self::ImageDecode => ENTRY,
            Self::TextureUpload => ENTRY,
            Self::UvVertices => ENTRY,
            Self::UvDraw => ENTRY,
            Self::UvCalibration => ENTRY,
            Self::UvReadback => ENTRY,
            Self::GameTables => ENTRY,
            Self::FontTables => ENTRY,
            Self::AudioBootstrap => ENTRY,
            Self::AreaRecords => ENTRY,
            Self::SceneTables => ENTRY,
            Self::SystemMessages => ENTRY,
            Self::PreScene => ENTRY,
            Self::IntroInit => ENTRY,
            Self::IntroFrame => ENTRY,
            Self::TitleFrame => ENTRY,
            Self::DeviceArrays => 0x436a90,
            Self::ConditionFragments => 0x415ec6,
            Self::InputCallback => 0x416190,
            Self::ResourceLookup => 0x423990,
            Self::ResourceRead => 0x423aa0,
            Self::AudioThread => 0x417f20,
        }
    }
    fn stop(&self) -> u32 {
        match self {
            Self::Application => STOP,
            Self::PacDirectory => 0xFFFFFFFE,
            Self::WindowProcedure => rbo_runtime::machine::CALLBACK_RETURN,
            Self::ApplicationWindow => 0x46DCDC,
            Self::WindowLifecycle => 0x46DD07,
            Self::TimerGates => 0xfffffffe,
            Self::CalendarSeed => 0xfffffffe,
            Self::PreEngine => 0x46dd19,
            Self::EnginePrefix => 0x439b8e,
            Self::SystemData => 0xfffffffe,
            Self::EngineSystem => 0x439b93,
            Self::EngineConfig => 0x439d10,
            Self::VisualPrefix => 0x439d42,
            Self::ImageDecode => 0x46afdd,
            Self::TextureUpload => 0x46b07b,
            Self::UvVertices => 0x46ab19,
            Self::UvDraw => 0x46b0ea,
            Self::UvCalibration => 0x439d47,
            Self::UvReadback => 0x46b103,
            Self::GameTables => 0x439d54,
            Self::FontTables => 0x439d61,
            Self::AudioBootstrap => 0x439d6e,
            Self::AreaRecords => 0x439d7b,
            Self::SceneTables => 0x439d80,
            Self::SystemMessages => 0x439d99,
            Self::PreScene => 0x439dec,
            Self::IntroInit => 0x439df8,
            Self::IntroFrame => 0x43971b,
            Self::TitleFrame => 0x439683,
            Self::DeviceArrays => 0xfffffffe,
            Self::ConditionFragments => 0x415ec9,
            Self::InputCallback => 0xfffffffe,
            Self::ResourceLookup => 0xfffffffe,
            Self::ResourceRead => 0xfffffffe,
            Self::AudioThread => 0xfffffffe,
        }
    }
    fn functions(&self) -> &'static [Function] {
        match self {
            Self::Application => &FUNCTIONS,
            Self::PacDirectory => &PAC_FUNCTIONS,
            Self::WindowProcedure => &WINDOW_FUNCTIONS,
            Self::ApplicationWindow => &CREATE_FUNCTIONS,
            Self::WindowLifecycle => &LIFECYCLE_FUNCTIONS,
            Self::TimerGates => &TIMER_FUNCTIONS,
            Self::CalendarSeed => &SEED_FUNCTIONS,
            Self::PreEngine => &PRE_ENGINE_FUNCTIONS,
            Self::EnginePrefix => &ENGINE_PREFIX_FUNCTIONS,
            Self::SystemData => &SYSTEM_FUNCTIONS,
            Self::EngineSystem => &ENGINE_SYSTEM_FUNCTIONS,
            Self::EngineConfig => &ENGINE_CONFIG_FUNCTIONS,
            Self::VisualPrefix => &VISUAL_PREFIX_FUNCTIONS,
            Self::ImageDecode => &IMAGE_DECODE_FUNCTIONS,
            Self::TextureUpload => &TEXTURE_UPLOAD_FUNCTIONS,
            Self::UvVertices => &UV_VERTEX_FUNCTIONS,
            Self::UvDraw => &UV_DRAW_FUNCTIONS,
            Self::UvCalibration => &UV_CALIBRATION_FUNCTIONS,
            Self::UvReadback => &UV_CALIBRATION_FUNCTIONS,
            Self::GameTables => &GAME_TABLE_FUNCTIONS,
            Self::FontTables => &FONT_TABLE_FUNCTIONS,
            Self::AudioBootstrap => &AUDIO_BOOTSTRAP_FUNCTIONS,
            Self::AreaRecords => &AREA_RECORD_FUNCTIONS,
            Self::SceneTables => &SCENE_TABLE_FUNCTIONS,
            Self::SystemMessages => &SYSTEM_MESSAGE_FUNCTIONS,
            Self::PreScene => &SYSTEM_MESSAGE_FUNCTIONS,
            Self::IntroInit => &INTRO_INIT_FUNCTIONS,
            Self::IntroFrame => &INTRO_FRAME_FUNCTIONS,
            Self::TitleFrame => &TITLE_FRAME_FUNCTIONS,
            Self::DeviceArrays => &DEVICE_ARRAY_FUNCTIONS,
            Self::ConditionFragments => &CONDITION_FRAGMENTS,
            Self::InputCallback => &INPUT_CALLBACK_FUNCTIONS,
            Self::ResourceLookup => &RESOURCE_FUNCTIONS,
            Self::ResourceRead => &RESOURCE_READ_FUNCTIONS,
            Self::AudioThread => &AUDIO_THREAD_FUNCTIONS,
        }
    }
}

fn x87_register(r: Register) -> Result<usize> {
    use Register::*;
    match r { ST0 => Ok(0), ST1 => Ok(1), ST2 => Ok(2), ST3 => Ok(3),
        ST4 => Ok(4), ST5 => Ok(5), ST6 => Ok(6), ST7 => Ok(7),
        _ => Err(format!("Expected x87 register, got {r:?}").into()) }
}
fn register(r: Register) -> Result<(usize, u32, u32)> {
    use Register::*;
    Ok(match r {
        EAX => (0, 0, 32),
        ECX => (1, 0, 32),
        EDX => (2, 0, 32),
        EBX => (3, 0, 32),
        ESP => (4, 0, 32),
        EBP => (5, 0, 32),
        ESI => (6, 0, 32),
        EDI => (7, 0, 32),
        AX => (0, 0, 16),
        CX => (1, 0, 16),
        DX => (2, 0, 16),
        BX => (3, 0, 16),
        SP => (4, 0, 16),
        BP => (5, 0, 16),
        SI => (6, 0, 16),
        DI => (7, 0, 16),
        AL => (0, 0, 8),
        CL => (1, 0, 8),
        DL => (2, 0, 8),
        BL => (3, 0, 8),
        AH => (0, 8, 8),
        CH => (1, 8, 8),
        DH => (2, 8, 8),
        BH => (3, 8, 8),
        _ => return Err(format!("Unsupported register {r:?}").into()),
    })
}

fn mask(width: u32) -> u32 {
    if width == 32 {
        u32::MAX
    } else {
        (1 << width) - 1
    }
}

fn address(i: &Instruction) -> Result<String> {
    let mut terms = vec![format!("{}u32", i.memory_displacement32())];
    if i.memory_base() != Register::None {
        let (r, _, w) = register(i.memory_base())?;
        if w != 32 {
            return Err("Non-32-bit address".into());
        }
        terms.push(format!("m.regs[{r}]"));
    }
    if i.memory_index() != Register::None {
        let (r, _, w) = register(i.memory_index())?;
        if w != 32 {
            return Err("Non-32-bit index".into());
        }
        terms.push(format!(
            "m.regs[{r}].wrapping_mul({})",
            i.memory_index_scale()
        ));
    }
    match i.segment_prefix() {
        Register::FS => terms.push("m.fs_base".into()),
        Register::None | Register::DS | Register::ES | Register::SS | Register::CS => {}
        _ => return Err("Unsupported segment base".into()),
    }
    let mut result = terms.remove(0);
    for term in terms {
        result = format!("{result}.wrapping_add({term})");
    }
    Ok(result)
}

fn width(i: &Instruction, operand: u32) -> Result<u32> {
    if i.op_kind(operand) == OpKind::Register {
        return Ok(register(i.op_register(operand))?.2);
    }
    if i.op_kind(operand) == OpKind::Memory {
        return Ok(match i.memory_size() {
            MemorySize::UInt8 | MemorySize::Int8 => 8,
            MemorySize::UInt16 | MemorySize::Int16 => 16,
            MemorySize::UInt32 | MemorySize::Int32 | MemorySize::DwordOffset => 32,
            _ => return Err(format!("Unsupported memory width {:?}", i.memory_size()).into()),
        });
    }
    Err("Operand has no write width".into())
}

fn read(i: &Instruction, operand: u32) -> Result<String> {
    use OpKind::*;
    Ok(match i.op_kind(operand) {
        Register => {
            let (r, shift, w) = register(i.op_register(operand))?;
            if w == 32 {
                format!("m.regs[{r}]")
            } else {
                format!("((m.regs[{r}] >> {shift}) & {}u32)", mask(w))
            }
        }
        Memory => format!(
            "(m.memory.read{}({})? as u32)",
            width(i, operand)?,
            address(i)?
        ),
        Immediate8 => format!("{}u32", i.immediate8()),
        Immediate16 => format!("{}u32", i.immediate16()),
        Immediate32 => format!("{}u32", i.immediate32()),
        Immediate8to32 => format!("{}u32", i.immediate8to32() as u32),
        Immediate8to16 => format!("{}u32", i.immediate8to16() as u16),
        _ => return Err(format!("Unsupported read operand {:?}", i.op_kind(operand)).into()),
    })
}

fn write(i: &Instruction, operand: u32, value: &str) -> Result<String> {
    Ok(match i.op_kind(operand) {
        OpKind::Register => {
            let (r, shift, w) = register(i.op_register(operand))?;
            if w == 32 {
                format!("m.regs[{r}]={value};")
            } else {
                let field = mask(w) << shift;
                format!(
                    "m.regs[{r}]=(m.regs[{r}] & {}u32)|(({value} << {shift}) & {field}u32);",
                    !field
                )
            }
        }
        OpKind::Memory => {
            let w = width(i, operand)?;
            format!("m.memory.write{w}({}, {value} as u{w})?;", address(i)?)
        }
        _ => return Err("Unsupported write operand".into()),
    })
}

fn condition(m: Mnemonic) -> Option<&'static str> {
    use Mnemonic::*;
    Some(match m {
        Jns => "m.flags&128==0",
        Js => "m.flags&128!=0",
        Jecxz => "m.regs[1]==0",
        Je => "m.flags&64!=0",
        Jne => "m.flags&64==0",
        Jb => "m.flags&1!=0",
        Jae => "m.flags&1==0",
        Ja => "m.flags&65==0",
        Jbe => "m.flags&65!=0",
        Jl => "((m.flags>>7)^(m.flags>>11))&1!=0",
        Jge => "((m.flags>>7)^(m.flags>>11))&1==0",
        Jle => "m.flags&64!=0 || ((m.flags>>7)^(m.flags>>11))&1!=0",
        Jg => "m.flags&64==0 && ((m.flags>>7)^(m.flags>>11))&1==0",
        _ => return None,
    })
}

/// Returns the emitted operations and whether the instruction terminates a block.
fn lower(i: &Instruction) -> Result<(String, bool)> {
    // Extend only the four free-list resets in 0044AEC0.
    let pool = match i.ip32() {
        0x44aedd => Some((0, 40152624)),
        0x44af00 => Some((1, 40068968)),
        0x44af23 => Some((2, 39827208)),
        0x44af44 => Some((3, 40131416)),
        _ => None,
    };
    if let Some((index, head)) = pool {
        if i.code() != iced_x86::Code::Mov_rm32_r32 || i.memory_displacement32() != head {
            return Err(format!("Spawn list reset changed at {:08x}", i.ip32()).into());
        }
        let (statement, end) = lower_original(i)?;
        return Ok((format!("{statement}\nm.extend_spawn_pool({index})?;"), end));
    }
    let (literal, replacement) = match i.ip32() {
        0x45e8f2 => ("40478400u32", "m.auxiliary_pool_base()"),
        0x45e906 => ("40494780u32", "m.auxiliary_pool_end()"),
        0x421e61 => ("32u32", "m.enemy_slot_count"),
        0x421e68 | 0x421e82 | 0x421ea2 | 0x421f68 | 0x4220d4 | 0x422952 =>
            ("11213520u32", "m.enemy_slots_base"),
        0x421e90 | 0x421eb0 | 0x422960 =>
            ("11213648u32", "(m.enemy_slots_base + 4 * m.enemy_slot_count)"),
        _ => return lower_original(i),
    };
    let (statement, end) = lower_original(i)?;
    if statement.matches(literal).count() != 1 {
        return Err(format!("Enemy slot instruction changed at {:08x}", i.ip32()).into());
    }
    Ok((statement.replace(literal, replacement), end))
}

fn lower_original(i: &Instruction) -> Result<(String, bool)> {
    if i.has_lock_prefix() {
        return Err("LOCK not supported in this cut".into());
    }
    let w = || width(i, 0);
    let r = |n| read(i, n);
    if matches!(
        i.mnemonic(),
        Mnemonic::Setge
            | Mnemonic::Setne
            | Mnemonic::Sete
            | Mnemonic::Setle
            | Mnemonic::Setl
            | Mnemonic::Setg
    ) {
        let branch = match i.mnemonic() {
            Mnemonic::Setge => Mnemonic::Jge,
            Mnemonic::Setne => Mnemonic::Jne,
            Mnemonic::Sete => Mnemonic::Je,
            Mnemonic::Setle => Mnemonic::Jle,
            Mnemonic::Setl => Mnemonic::Jl,
            Mnemonic::Setg => Mnemonic::Jg,
            _ => unreachable!(),
        };
        let predicate = condition(branch).ok_or("Missing SETcc predicate")?;
        return Ok((
            format!("let value=({predicate}) as u32;{}", write(i, 0, "value")?),
            false,
        ));
    }
    let s = if let Some(c) = condition(i.mnemonic()) {
        return Ok((
            format!(
                "return Ok(Flow::Jump(if {c} {{ {} }} else {{ {} }}));",
                i.near_branch32(),
                i.next_ip32()
            ),
            true,
        ));
    } else {
        match i.mnemonic() {
            Mnemonic::Mov => {
                let value = r(1)?;
                format!("let value={value};\n{}", write(i, 0, "value")?)
            }
            Mnemonic::Lea => format!("let value={};\n{}", address(i)?, write(i, 0, "value")?),
            Mnemonic::Xchg
                if i.op_kind(0) == OpKind::Register && i.op_kind(1) == OpKind::Register =>
            {
                format!(
                    "let left={};let right={};{}{}",
                    r(0)?,
                    r(1)?,
                    write(i, 0, "right")?,
                    write(i, 1, "left")?
                )
            }
            Mnemonic::Push => format!("let value={};m.push32(value)?;", r(0)?),
            Mnemonic::Pop if i.op_kind(0) == OpKind::Register => {
                format!("let value=m.pop32()?;{}", write(i, 0, "value")?)
            }
            Mnemonic::Add | Mnemonic::Sub => {
                let method = if i.mnemonic() == Mnemonic::Add {
                    "add"
                } else {
                    "sub"
                };
                format!(
                    "let value=m.{method}({},{},{});{}",
                    r(0)?,
                    r(1)?,
                    w()?,
                    write(i, 0, "value")?
                )
            }
            Mnemonic::Cmp => format!("m.sub({},{},{});", r(0)?, r(1)?, w()?),
            Mnemonic::Test => format!("m.logic({}&{},{});", r(0)?, r(1)?, w()?),
            Mnemonic::Xor | Mnemonic::Or | Mnemonic::And => {
                let op = match i.mnemonic() {
                    Mnemonic::Xor => "^",
                    Mnemonic::Or => "|",
                    _ => "&",
                };
                format!(
                    "let value=m.logic({}{op}{},{});{}",
                    r(0)?,
                    r(1)?,
                    w()?,
                    write(i, 0, "value")?
                )
            }
            Mnemonic::Inc => format!(
                "let value=m.inc({},{});{}",
                r(0)?,
                w()?,
                write(i, 0, "value")?
            ),
            Mnemonic::Dec => format!(
                "let value=m.dec({},{});{}",
                r(0)?,
                w()?,
                write(i, 0, "value")?
            ),
            Mnemonic::Neg => format!(
                "let value=m.sub(0,{},{});{}",
                r(0)?,
                w()?,
                write(i, 0, "value")?
            ),
            Mnemonic::Sbb => format!(
                "let value=m.sbb({},{},{});{}",
                r(0)?,
                r(1)?,
                w()?,
                write(i, 0, "value")?
            ),
            Mnemonic::Adc => format!(
                "let value=m.adc({},{},{});{}",
                r(0)?,
                r(1)?,
                w()?,
                write(i, 0, "value")?
            ),
            Mnemonic::Cdq => "m.regs[2]=((m.regs[0] as i32)>>31) as u32;".into(),
            Mnemonic::Imul if i.op_count() == 1 && w()? == 32 => format!("let value={};m.imul_wide32(value);", r(0)?),
            Mnemonic::Mul if w()? == 32 => format!("let value={};m.mul32(value);", r(0)?),
            Mnemonic::Imul if i.op_count() == 2 && w()? == 32 => format!(
                "let value=m.imul32({},{});{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Div | Mnemonic::Idiv if w()? == 32 => format!(
                "let value={};m.div32(value,{})?;",
                r(0)?,
                i.mnemonic() == Mnemonic::Idiv
            ),
            Mnemonic::Rcr if w()? == 32 => format!(
                "let value=m.rcr32({},{});{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Fild if i.memory_size() == MemorySize::Int32 => {
                format!("let value={};m.fpu.fild32(value as i32)?;", r(0)?)
            }
            Mnemonic::Fiadd | Mnemonic::Fimul if i.memory_size() == MemorySize::Int32 => {
                let operation = if i.mnemonic() == Mnemonic::Fiadd { "Add" } else { "Multiply" };
                format!("let value={};m.fpu.integer_binary(value as i32,rbo_runtime::x87::Binary::{operation})?;", r(0)?)
            }
            Mnemonic::Fld if i.op0_kind() == OpKind::Register =>
                format!("m.fpu.duplicate_register({})?;", x87_register(i.op0_register())?),
            Mnemonic::Fld if i.memory_size() == MemorySize::Float64 =>
                format!("let value=u64::from_le_bytes(m.memory.read({},8)?.try_into().unwrap());m.fpu.fld64(value)?;", address(i)?),
            Mnemonic::Fabs => "m.fpu.absolute()?;".into(),
            Mnemonic::Fxch => format!("m.fpu.exchange_register({})?;", x87_register(i.op_register(i.op_count()-1))?),
            Mnemonic::Fst | Mnemonic::Fstp if i.op0_kind() == OpKind::Register =>
                format!("m.fpu.store_register({},{})?;", x87_register(i.op0_register())?, i.mnemonic() == Mnemonic::Fstp),
            Mnemonic::Fadd | Mnemonic::Fsub | Mnemonic::Fsubr | Mnemonic::Fmul | Mnemonic::Fdiv | Mnemonic::Fdivr
                | Mnemonic::Faddp | Mnemonic::Fsubp | Mnemonic::Fsubrp | Mnemonic::Fmulp | Mnemonic::Fdivp | Mnemonic::Fdivrp
                if i.op0_kind() == OpKind::Register && i.op1_kind() == OpKind::Register => {
                let operation = match i.mnemonic() {
                    Mnemonic::Fadd | Mnemonic::Faddp => "Add",
                    Mnemonic::Fsub | Mnemonic::Fsubr | Mnemonic::Fsubp | Mnemonic::Fsubrp => "Subtract",
                    Mnemonic::Fmul | Mnemonic::Fmulp => "Multiply", _ => "Divide" };
                let reverse = matches!(i.mnemonic(), Mnemonic::Fsubr | Mnemonic::Fsubrp | Mnemonic::Fdivr | Mnemonic::Fdivrp);
                let pop = matches!(i.mnemonic(), Mnemonic::Faddp | Mnemonic::Fsubp | Mnemonic::Fsubrp | Mnemonic::Fmulp | Mnemonic::Fdivp | Mnemonic::Fdivrp);
                format!("m.fpu.binary_register({},{},rbo_runtime::x87::Binary::{operation},{reverse},{pop})?;",
                    x87_register(i.op0_register())?, x87_register(i.op1_register())?)
            }
            Mnemonic::Fmul if i.memory_size() == MemorySize::Float64 =>
                format!("let value=u64::from_le_bytes(m.memory.read({},8)?.try_into().unwrap());m.fpu.binary64(value,rbo_runtime::x87::Binary::Multiply)?;", address(i)?),
            Mnemonic::Wait => "m.fpu.wait()?;".into(),
            Mnemonic::Fnstcw => format!("m.memory.write({},&m.fpu.control.to_le_bytes())?;",address(i)?),
            Mnemonic::Fldcw => format!("m.load_x87_control({})?;",address(i)?),
            Mnemonic::Fistp if i.memory_size()==MemorySize::Int64 => format!("let destination={};m.memory.validate_write(destination,8)?;let value=m.fpu.fistp64()?;m.memory.write(destination,&value.to_le_bytes())?;",address(i)?),
            Mnemonic::Fild if i.memory_size() == MemorySize::Int64 => {
                format!("let value=i64::from_le_bytes(m.memory.read({},8)?.try_into().unwrap());m.fpu.fild64(value)?;", address(i)?)
            }
            Mnemonic::Fidiv if i.memory_size() == MemorySize::Int32 => {
                format!("let value={};m.fpu.fidiv32(value as i32)?;", r(0)?)
            }
            Mnemonic::Fsub if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?^0x80000000;m.fpu.add32(value)?;",
                address(i)?
            ),
            Mnemonic::Fsubr if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?;m.fpu.reverse_subtract32(value)?;",
                address(i)?
            ),
            Mnemonic::Fadd if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?;m.fpu.add32(value)?;",
                address(i)?
            ),
            Mnemonic::Fdiv if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?;m.fpu.divide32(value)?;",
                address(i)?
            ),
            Mnemonic::Fdivr if i.memory_size()==MemorySize::Float32 => format!("let value=m.memory.read32({})?;m.fpu.reverse_divide32(value)?;",address(i)?),
            Mnemonic::Fcomp if i.memory_size() == MemorySize::Float32 => {
                let visual=matches!(i.ip32(),0x401a5f|0x401a72|0x401a85|0x401a98|0x401aab|0x401abe|0x401ad1|0x401ae4|0x44692a|0x44693d|0x446950|0x446963|0x446976|0x446989|0x44699c|0x4469af|0x44756a|0x44757d|0x447590|0x4475a3|0x4475b6|0x4475c9|0x4475dc|0x4475ef);
                if visual && (i.memory_base()!=Register::None||i.memory_index()!=Register::None||!matches!(i.memory_displacement32(),0x47a27c|0x47a280)){return Err("Reviewed visual clipping operand changed".into());}
                let extension=if visual{format!("let value=m.visual_comparison({},value);",i.ip32())}else{String::new()};
                format!("let value=m.memory.read32({})?;{extension}m.fpu.compare32_pop(value)?;",address(i)?)
            },
            Mnemonic::Fcom if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?;m.fpu.compare32(value,0)?;", address(i)?),
            Mnemonic::Fcom | Mnemonic::Fcomp if i.op0_kind() == OpKind::Register => format!(
                "m.fpu.compare_register({},{})?;", x87_register(i.op_register(i.op_count()-1))?,
                if i.mnemonic()==Mnemonic::Fcomp {1} else {0}),
            Mnemonic::Fcompp => "m.fpu.compare_register(1,2)?;".into(),
            Mnemonic::Fpatan => "m.fpu.atan_pop()?;".into(),
            Mnemonic::Fst | Mnemonic::Fstp if i.memory_size() == MemorySize::Float64 =>
                format!("m.fst64({},{})?;",address(i)?,i.mnemonic()==Mnemonic::Fstp),
            Mnemonic::Fnstsw if i.op0_register() == Register::AX => {
                "m.regs[0]=(m.regs[0]&0xffff0000)|m.fpu.status as u32;".into()
            }
            Mnemonic::Fst if i.memory_size() == MemorySize::Float32 => {
                format!("m.fst32({})?;", address(i)?)
            }
            Mnemonic::Fld
                if i.op0_kind() == OpKind::Register && i.op0_register() == Register::ST1 =>
            {
                "m.fpu.duplicate_register(1)?;".into()
            }
            Mnemonic::Fld if i.memory_size() == MemorySize::Float32 => format!(
                "let value=m.memory.read32({})?;m.fpu.fld32(value)?;",
                address(i)?
            ),
            Mnemonic::Fchs => "m.fpu.change_sign()?;".into(),
            Mnemonic::Faddp if i.op0_register() == Register::ST1 => "m.fpu.add_and_pop()?;".into(),
            Mnemonic::Fmul if i.memory_size() == MemorySize::Float32 => {
                format!(
                    "m.fmul32({})?;",
                    address(i)?
                )
            }
            Mnemonic::Fld
                if i.op0_kind() == OpKind::Register && i.op0_register() == Register::ST0 =>
            {
                "m.fpu.duplicate_top()?;".into()
            }
            Mnemonic::Fstp
                if i.op0_kind() == OpKind::Register && i.op0_register() == Register::ST0 =>
            {
                "m.fpu.discard_top()?;".into()
            }
            Mnemonic::Fsin => "m.fpu.sin()?;".into(),
            Mnemonic::Fcos => "m.fpu.cos()?;".into(),
            Mnemonic::Fptan => "m.fpu.tan()?;".into(),
            Mnemonic::Fstp if i.memory_size() == MemorySize::Float32 => {
                format!("m.fstp32({})?;", address(i)?)
            }
            Mnemonic::Imul if i.op_count() == 1 && w()? == 8 => {
                format!("let value={};m.imul8(value);", r(0)?)
            }
            Mnemonic::Shl | Mnemonic::Shr if [8, 16].contains(&w()?) => format!(
                "let value=m.shift_narrow({},{},{},{} )?;{}",
                r(0)?,
                r(1)?,
                w()?,
                i.mnemonic() == Mnemonic::Shl,
                write(i, 0, "value")?
            ),
            Mnemonic::Shl if w()? == 32 => format!(
                "let value=m.shl({},{});{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Movzx => format!("let value={};{}", r(1)?, write(i, 0, "value")?),
            Mnemonic::Movsx if w()? == 32 => {
                let source_width = width(i, 1)?;
                format!(
                    "let value=({} as u{source_width} as i{source_width} as i32) as u32;{}",
                    r(1)?,
                    write(i, 0, "value")?
                )
            }
            Mnemonic::Imul if i.op_count() == 3 && w()? == 32 => format!(
                "let value=m.imul32({},{});{}",
                r(1)?,
                r(2)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Sar if w()? == 32 => format!(
                "let value=m.sar32({},{});{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Leave => "m.regs[4]=m.regs[5];m.regs[5]=m.pop32()?;".into(),
            Mnemonic::Not => format!(
                "let value=!({}) & {}u32;{}",
                r(0)?,
                mask(w()?),
                write(i, 0, "value")?
            ),
            Mnemonic::Shr if w()? == 32 => format!(
                "let value=m.shr({},{})?;{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Shr if w()? == 8 => format!(
                "let value=m.shr8({},{});{}",
                r(0)?,
                r(1)?,
                write(i, 0, "value")?
            ),
            Mnemonic::Scasb if i.code() == Code::Scasb_AL_m8 => {
                format!("m.scasb({})?;", i.has_repne_prefix())
            }
            Mnemonic::Cmpsd if i.code() == Code::Cmpsd_m32_m32 && !i.has_repne_prefix() => {
                format!("m.cmps32({})?;", i.has_rep_prefix())
            }
            Mnemonic::Cmpsb if i.code() == Code::Cmpsb_m8_m8 && !i.has_repne_prefix() => {
                format!("m.cmps8({})?;",i.has_rep_prefix())
            }
            Mnemonic::Movsb if i.code() == Code::Movsb_m8_m8 => {
                format!("m.movs(1,{})?;", i.has_rep_prefix())
            }
            Mnemonic::Movsw if i.code() == Code::Movsw_m16_m16 => {
                format!("m.movs(2,{})?;", i.has_rep_prefix())
            }
            Mnemonic::Movsd if i.code() == Code::Movsd_m32_m32 => {
                format!("m.movs(4,{})?;", i.has_rep_prefix())
            }
            Mnemonic::Stosb if i.code() == Code::Stosb_m8_AL => {
                format!("m.stosb({})?;", i.has_rep_prefix() || i.has_repne_prefix())
            }
            Mnemonic::Stosd if i.code() == Code::Stosd_m32_EAX => {
                format!("m.stosd({})?;", i.has_rep_prefix() || i.has_repne_prefix())
            }
            Mnemonic::Stosw if i.code() == Code::Stosw_m16_AX => {
                format!("m.stosw({})?;", i.has_rep_prefix() || i.has_repne_prefix())
            }
            Mnemonic::Call => {
                let target = if i.op_kind(0) == OpKind::NearBranch32 {
                    format!("{}u32", i.near_branch32())
                } else {
                    r(0)?
                };
                return Ok((
                    format!(
                        "let target={target};return Ok(Flow::Call{{target,return_to:{}}});",
                        i.next_ip32()
                    ),
                    true,
                ));
            }
            Mnemonic::Jmp if i.op_kind(0) == OpKind::NearBranch32 => {
                return Ok((
                    format!("return Ok(Flow::Jump({}));", i.near_branch32()),
                    true,
                ))
            }
            Mnemonic::Jmp => {
                return Ok((
                    format!("let target={};return Ok(Flow::Jump(target));", r(0)?),
                    true,
                ))
            }
            Mnemonic::Ret => {
                return Ok((
                    format!(
                        "return Ok(Flow::Return({}));",
                        if i.op_count() == 0 {
                            0
                        } else {
                            i.immediate16()
                        }
                    ),
                    true,
                ))
            }
            Mnemonic::Std => "m.flags |= 0x400;".into(),
            Mnemonic::Cld => "m.flags &= !0x400;".into(),
            Mnemonic::Nop => String::new(),
            _ => {
                return Err(format!(
                    "Unsupported AOT instruction {:?} at {:08x}",
                    i.code(),
                    i.ip32()
                )
                .into())
            }
        }
    };
    Ok((s, false))
}

/// Recognize a complete ordered sum of two to four products within one CFG
/// block. Emit a checked kernel call plus the entire original scalar lowering.
/// Operand addresses and source PCs are generated locally from the user's PE.
fn dot_expression(block:&[&Instruction])->Result<Option<(usize,String)>>{
    let mut cursor=0usize;let mut terms=Vec::new();
    let pair=|cursor:&mut usize|->Result<Option<String>>{
        let Some(load)=block.get(*cursor)else{return Ok(None);};
        if load.code()!=Code::Fld_m32fp{return Ok(None);}
        let left=format!("Some({})",address(load)?);*cursor+=1;
        let right=if let Some(mul)=block.get(*cursor).filter(|i|i.code()==Code::Fmul_m32fp){*cursor+=1;format!("Some({})",address(mul)?)}else{"None".into()};
        Ok(Some(format!("[{left},{right}]")))
    };
    let Some(first)=pair(&mut cursor)?else{return Ok(None);};terms.push(first);
    loop{
        let Some(i)=block.get(cursor)else{return Ok(None);};
        if i.code()==Code::Fstp_m32fp&&terms.len()>=2{
            cursor+=1;
            let pcs=block[..cursor].iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            return Ok(Some((cursor,format!("m.try_dot32(&[{pcs}],&[{}],{})?",terms.join(","),address(i)?))));
        }
        if terms.len()==4{return Ok(None);}
        if i.code()==Code::Fadd_m32fp{
            terms.push(format!("[Some({}),None]",address(i)?));cursor+=1;continue;
        }
        let Some(next)=pair(&mut cursor)?else{return Ok(None);};
        let Some(add)=block.get(cursor)else{return Ok(None);};
        if add.code()!=Code::Faddp_sti_st0||add.op0_register()!=Register::ST1||add.op1_register()!=Register::ST0{return Ok(None);}
        cursor+=1;terms.push(next);
    }
}

// Direct links only to ordinary blocks in the same generated module. The
// original Flow selects the branch. Leave indirect targets and calls alone.
// The only back edge is the node scan, emitted as a loop, never recursion.
fn hot_successors(pc: u32) -> &'static [u32] {
    match pc {
        // Stage gameplay 0044ace0. Link only reviewed forward successors.
        // Loop exits use the function dispatcher.
        0x44ace7 => &[0x44ae5d, 0x44acf3],
        0x44acf3 => &[0x44acfa],
        0x44acfa => &[0x44ad08, 0x44acff],
        0x44acff => &[0x44ae1b, 0x44ad08],
        0x44ad08 => &[0x44ad47, 0x44ad10],
        0x44ad10 => &[0x44ad39, 0x44ad19],
        0x44ad19 => &[0x44ad39, 0x44ad25],
        0x44ad25 => &[0x44ad47, 0x44ad2a],
        0x44ad2a => &[0x44ad47],
        0x44ad39 => &[0x44ad47],
        0x44ad47 => &[0x44adb8, 0x44ad4c],
        0x44ad4c => &[0x44adb8, 0x44ad5d],
        0x44ad5d => &[0x44adb8, 0x44ad6d],
        0x44ad6d => &[0x44ad79, 0x44ad77],
        0x44ad77 => &[0x44ad79],
        0x44ad80 => &[0x44ad97, 0x44ad94],
        0x44ad94 => &[0x44ad97],
        0x44ad97 => &[0x44adb8, 0x44ad9d],
        0x44ad9d => &[0x44adb8, 0x44ada4],
        0x44ada4 => &[0x44adb8, 0x44adae],
        0x44adae => &[0x44adb8],
        0x44adb8 => &[0x44ae1b, 0x44adc9],
        0x44adc9 => &[0x44ae1b, 0x44add9],
        0x44ade3 => &[0x44adfa, 0x44adf7],
        0x44adf7 => &[0x44adfa],
        0x44adfa => &[0x44ae1b, 0x44ae00],
        0x44ae00 => &[0x44ae1b, 0x44ae07],
        0x44ae07 => &[0x44ae1b, 0x44ae11],
        0x44ae11 => &[0x44ae1b],
        0x44ae1b => &[0x44ae51, 0x44ae20],
        0x44ae20 => &[0x44ae4d, 0x44ae27],
        0x44ae27 => &[0x44ae51, 0x44ae3b],
        0x44ae3b => &[0x44ae51],
        0x44ae4d => &[0x44ae51],
        0x44ae51 => &[0x44ae5b],
        0x44ae5b => &[0x44ae5d],
        // Signed angle normalization. Link both correction and skip branches.
        0x410890 => &[0x4108b7, 0x4108b9],
        0x4108b7 => &[0x4108b9],
        0x4108b9 => &[0x4108bd, 0x4108c3],
        0x4108bd => &[0x4108c3],
        0x4108c3 => &[0x4108c7, 0x4108cd],
        0x4108c7 => &[0x4108cd],
        0x43be90 => &[0x43be9b, 0x43be9c],
        0x43be9c => &[0x43bea4, 0x43bec0],
        0x43bea4 => &[0x43beae, 0x43bec6],
        0x43beae => &[0x43beae, 0x43bebe],
        0x43bec0 => &[0x43bec6],
        // FOB context setup and operand paths. Leave calls, lifetime checks
        // and indirect opcode selection with the existing dispatcher.
        0x428aa0 => &[0x428aa6],
        0x428aa6 => &[0x428aa7],
        0x428aa7 => &[0x428aae],
        0x428aae => &[0x428aaf],
        0x428aaf => &[0x428ab5],
        0x428ab5 => &[0x428aba],
        0x428aba => &[0x428abd],
        0x428abd => &[0x428ada, 0x428abf],
        0x428abf => &[0x428ac0],
        0x428ac0 => &[0x428e46, 0x428ac6],
        0x428ac6 => &[0x428acc],
        0x428acc => &[0x428acd],
        0x428acd => &[0x428ad2],
        0x428ad2 => &[0x428ad3],
        0x428ad3 => &[0x428ad9],
        0x428b3d => &[0x428b40],
        0x428b40 => &[0x428b43],
        0x428b43 => &[0x428d97, 0x428b49],
        0x428b49 => &[0x428b4c],
        0x428b4c => &[0x428d8a, 0x428b52],
        0x428b57 => &[0x428b5a],
        0x428b5a => &[0x428b5c],
        0x428d2c => &[0x428d2f],
        0x428d2f => &[0x428ada],
        0x428ada => &[0x428ae0],
        0x428ae0 => &[0x428ae6],
        0x428ae6 => &[0x428ae8],
        0x428ae8 => &[0x428aea],
        0x428aea => &[0x428aec],
        0x428aec => &[0x428af0],
        0x428af0 => &[0x428af3],
        0x428af3 => &[0x428af9],
        0x428b00 => &[0x428b03],
        0x428b03 => &[0x428b05],
        0x428b0a => &[0x428b0c],
        0x428b2e => &[0x428b31],
        0x428b31 => &[0x428b33],
        0x428b33 => &[0x428b37],
        0x428b37 => &[0x428b38],
        0x428b17 => &[0x428b1a],
        0x428b1a => &[0x428b1c],
        0x428b1c => &[0x428b21],
        0x428b21 => &[0x428b23],
        0x428b23 => &[0x428b29],
        0x427b60 => &[0x427b65],
        0x427b65 => &[0x427b6b],
        0x427b6b => &[0x427b6d],
        0x427b6d => &[0x427b6f],
        0x427b6f => &[0x427b71],
        0x427b71 => &[0x427b75],
        0x427b75 => &[0x427b78],
        0x427b78 => &[0x427b7e],
        0x40f7b5 => &[0x40f81a, 0x40f822],
        0x40f81a | 0x40f822 => &[0x40f825],
        _ => &[],
    }
}

#[test]
#[ignore = "requires RBO_TEST_EXE and either RBO_TEST_RUNTIME or rustfmt"]
fn reviewed_dispatch_paths() -> Result<()> {
    use std::{io::Write, process::{Command, Stdio}};
    let bytes = read_exe(Path::new(&std::env::var("RBO_TEST_EXE")?))?;
    assert_eq!(sha256(&bytes), BASE_SHA256);
    let mut functions = InitProfile::TitleFrame.functions().to_vec();
    functions.extend_from_slice(START_SCENE_ADDITIONS);
    functions.extend_from_slice(START_SCRIPT_ADDITIONS);
    let entries = functions.iter().map(|f| f.start).collect();
    let mut edges = 0;
    for pc in [0x44ace0, 0x410890, 0x40f680, 0x434480, 0x4342a0, 0x4341f0, 0x43be90, 0x428aa0, 0x427b60, 0x40f7a0, 0x4101d0, 0x410590, 0x47010c, 0x411588, 0x405aa0, 0x405c10, 0x44e960, 0x44eaa0, 0x44ebc0] {
        let function = functions.iter().find(|f| f.start == pc).unwrap();
        let (body, blocks) = generate_function(&bytes, function, &entries)?;
        if pc == 0x410890 { assert!(body.contains("m.try_rotation_finish()")); }
        if pc == 0x40f680 { assert!(body.contains("m.try_identity_copy()")); }
        if pc == 0x434480 {
            let call = executable_bytes(&bytes, 0x43449e, 5)?;
            assert_eq!(call[0], 0xe8);
            assert_eq!(0x4344a3u32.wrapping_add(u32::from_le_bytes(call[1..].try_into()?)), 0x4342a0);
        }
        if pc == 0x4342a0 {
            assert!(body.contains("m.inc("));
            assert!(body.contains(&format!("Flow::Jump({})", 0x4341f0)));
        }
        if pc == 0x428aa0 {
            assert!(body.contains("stop_destroyed_fob_context"));
            assert!(body.contains("pub fn b_00428ada(m:&mut Machine)->Result<Flow>{\nif let Some(next) = m.try_fob_opcode::<false>() {"));
            assert!(body.contains("let head = match b_00428af9(m)?"));
            assert!(body.contains(&format!("{} => {},", 0x428b00, 0x426a20)));
            assert!(body.contains("m.link_block(head + 5)"));
            assert!(body.contains("if m.link_block(4360986) { return b_00428b1a(m); }"));
        }
        if pc == 0x43be90 {
            assert!(body.contains("m.try_entity_link_walk()"));
            assert!(body.contains("let mut linked_backedge = false;"));
            assert!(body.contains("linked_backedge = true; continue;"));
        }
        if pc == 0x427b60 { assert!(body.contains("pub fn b_00427b60(m:&mut Machine)->Result<Flow>{\nif let Some(next) = m.try_fob_opcode::<true>() {")); }
        if pc == 0x411588 { assert!(body.contains("m.try_truncate_call(")); }
        if matches!(pc, 0x405aa0 | 0x405c10) { assert!(body.contains("m.resolve_character_slot_conflict();")); }
        if pc == 0x40f7a0 {
            assert!(body.contains("try_vertex_depth32("));
            assert!(body.contains("try_vertex_group()"));
            assert!(body.contains("impl rbo_runtime::x87::MatrixPlan<3,3> for FixedOrder"));
        }
        for &address in &blocks {
            for &next in hot_successors(address) {
                assert!(blocks.contains(&next));
                assert!(body.contains(&format!("m.link_block({next})")));
                edges += 1;
            }
        }
        if let Ok(runtime) = std::env::var("RBO_TEST_RUNTIME") {
            let mut check = Command::new("rustc");
            let mut input = body.clone();
            let executable = if matches!(pc, 0x427b60 | 0x428aa0) {
                let (head, low, high, first_next, limit, dst) = if pc == 0x427b60 {
                    (0x427b60, 0x427b7e, 0x427c11, 0x427b65, 27, 0)
                } else {
                    (0x428ada, 0x428af9, 0x428dd5, 0x428ae0, 25, 2)
                };
                // Execute generated entry points with synthetic guest memory.
                // More than eight actions leaves the erroneous scalar edge
                // available if the fused return is ever swallowed again.
                input.push_str(&format!(r#"
fn main() {{
    use rbo_runtime::{{Memory,Permission}};
    for opcode in [0u16,{limit},{limit}+1,65535] {{
        let mut memory=Memory::default();
        memory.map(0xab0000,0x10000,Permission::ReadWrite,"synthetic FOB slots",&[]).unwrap();
        memory.map(0x10000,0x10000,Permission::ReadWrite,"synthetic FOB record",&[]).unwrap();
        let mut m=Machine::from_image(memory,vec![],b"",false).unwrap();
        m.memory.write32(0xab6b64,0x10000).unwrap();
        m.memory.write32(0xab2244,0x10004).unwrap();
        m.memory.write32(0x10000,0x10100).unwrap();
        m.memory.write32(0x10004,6).unwrap();
        m.memory.write16(0x10106,opcode).unwrap();
        m.pc={head};m.budget=8;
        let stop=if opcode>{limit} {{{high}}}else{{{low}}};
        assert!(matches!(m.advance_slice(b_{head:08x},stop,64).unwrap(),rbo_runtime::machine::Suspension::Stopped));
        assert_eq!((m.pc,m.steps,m.regs[{dst}]),(stop,8,u32::from(opcode)));
        m.pc={head};m.steps=0;
        assert!(matches!(m.advance_slice(b_{head:08x},stop,1).unwrap(),rbo_runtime::machine::Suspension::Yielded));
        assert_eq!((m.pc,m.steps),({first_next},1));
    }}
}}
"#));
                let path = std::env::temp_dir().join(format!("rbo-fob-check-{}-{pc:08x}.exe", std::process::id()));
                check.args(["--crate-type=bin", "--edition=2021", "-o"]).arg(&path);
                Some(path)
            } else if matches!(pc, 0x44e960 | 0x44eaa0 | 0x44ebc0) {
                let mut cases = String::new();
                for address in &blocks { cases.push_str(&format!("{address} => b_{address:08x}(m),\n")); }
                // Execute the real generated source prologues up to the
                // original CRT filename service. The three numerical helper
                // calls in the writer are inert fixture returns; they leave
                // the original cdecl arguments and source stack unchanged.
                input.push_str(&format!(r#"
fn check_dispatch(m:&mut Machine)->Result<Flow> {{
    match m.pc {{
        {cases}
        4584992 | 4588032 | 4584912 => {{ m.regs[0]=0; Ok(Flow::Return(0)) }},
        other => Err(format!("Unexpected fixture address {{other:08x}}")),
    }}
}}
fn main() {{
    use rbo_runtime::{{Memory,Permission,Request,image::Import,machine::Suspension}};
    for owner in 0..3u32 {{ for index in [0u32,14] {{
        let mut memory=Memory::default();
        memory.map(0x48c000,4096,Permission::ReadWrite,"format literal",&[]).unwrap();
        memory.write(4767924,b".\\Data\\SaveData\\chr_data%02d.sav\0").unwrap();
        memory.map(0x2657c88,0x598*3,Permission::ReadWrite,"character records",&[]).unwrap();
        let imports=vec![Import{{stub:0x46fed7,slot:0,library:"RBOCRT".into(),name:Some("FormatTitleBackground".into()),ordinal:None}}];
        let mut m=Machine::from_image(memory,imports,b"",false).unwrap();
        m.pc={pc};
        match {pc} {{
            0x44e960 => {{m.push32(0x2657c88+owner*0x598).unwrap();m.push32(index).unwrap();m.push32(0x44ea91).unwrap();}},
            0x44eaa0 => {{m.push32(index).unwrap();m.push32(owner).unwrap();m.push32(0x40605e).unwrap();}},
            _ => {{m.push32(index).unwrap();m.push32(0x4075c7).unwrap();m.regs[6]=0x494200+owner*0x1018;}},
        }}
        let Suspension::Service(service)=m.advance_slice(check_dispatch,0xdeadbeef,256).unwrap() else {{panic!("Missing formatter")}};
        assert!(matches!(service.request,Request::FormatCharacterDataPath{{index:slot,..}} if slot==index+1));
        let sp=m.regs[4];let read=|o|m.memory.read32(sp+o).unwrap();
        match {pc} {{
            0x44e960 => {{assert_eq!(read(0),0x44e980);assert_eq!(read(1732),0x44ea91);assert_eq!(read(1736),index);assert_eq!(read(1740),0x2657c88+owner*0x598);}},
            0x44eaa0 => {{assert_eq!(read(0),0x44eb2c);assert_eq!(read(1760),owner);assert_eq!(read(1764),index);}},
            _ => {{assert_eq!(read(0),0x44ebdb);assert_eq!(read(276),0x4075c7);assert_eq!(read(280),index);assert_eq!(m.regs[6],0x494200+owner*0x1018);}},
        }}
    }} }}
}}
"#));
                let path=std::env::temp_dir().join(format!("rbo-character-frame-{}-{pc:08x}.exe",std::process::id()));
                check.args(["--crate-type=bin","--edition=2021","-o"]).arg(&path);
                Some(path)
            } else {
                check.args(["--crate-type=lib", "--edition=2021", "--emit=metadata", "-o", "-"]);
                None
            };
            check.arg("--extern").arg(format!("rbo_runtime={runtime}"));
            for dep in std::env::split_paths(&std::env::var_os("RBO_TEST_DEPS").unwrap()) {
                check.arg("-L").arg(dep);
            }
            let mut child = check.arg("-").stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
            child.stdin.take().unwrap().write_all(input.as_bytes())?;
            assert!(child.wait()?.success(), "types at {pc:08x}");
            if let Some(path) = executable {
                let result = Command::new(&path).status();
                std::fs::remove_file(&path)?;
                assert!(result?.success(), "generated fixture execution at {pc:08x}");
            }
        } else {
            let mut parser = Command::new("rustfmt").args(["--emit", "stdout"])
                .stdin(Stdio::piped()).stdout(Stdio::null()).spawn()?;
            parser.stdin.take().unwrap().write_all(body.as_bytes())?;
            assert!(parser.wait()?.success(), "syntax at {pc:08x}");
        }
    }
    assert_eq!(edges, 138);
    Ok(())
}

#[test]
#[ignore = "requires RBO_TEST_EXE pointing to the read-only reference executable"]
fn title_settings_hooks_are_emitted_at_reviewed_boundaries() -> Result<()> {
    let bytes = read_exe(Path::new(&std::env::var("RBO_TEST_EXE")?))?;
    assert_eq!(sha256(&bytes), BASE_SHA256);
    let functions = InitProfile::TitleFrame.functions();
    let entries = functions.iter().map(|function| function.start).collect();
    let cases: &[(u32, &[u32], &[u32])] = &[
        (0x40e850, &[0x40ec1b], &[]),
        (0x46b900, &[0x46ba09, 0x46ba89, 0x46ba8e], &[]),
        (0x46bb90, &[0x46bd29, 0x46bd4a, 0x46becb, 0x46bf47], &[0x46bc84, 0x46c021]),
        (0x46c040, &[0x46c046], &[0x46c074]),
        (0x46c080, &[0x46c0a5], &[0x46c13b]),
        (0x46c170, &[0x46c175], &[0x46c179]),
    ];
    for &(entry, hooks, targets) in cases {
        let function = functions.iter().find(|function| function.start == entry).unwrap();
        let (body, blocks) = generate_function(&bytes, function, &entries)?;
        for hook in hooks {
            assert!(body.contains(&format!("m.title_settings_hook({hook})")));
        }
        for target in targets {
            assert!(blocks.contains(target), "uncompiled jump target {target:#x}");
        }
    }
    Ok(())
}

// Only non-faulting full-width integer instructions, entirely within one
// decoded basic block. No flag readers, partial registers or memory operands.
fn register_run(source: &mut String, instructions: &[&Instruction]) -> Result<usize> {
    use Mnemonic::{Add, And, Cmp, Mov, Or, Sub, Test, Xor};
    let count = instructions.iter().take(12).take_while(|i| {
        matches!(i.mnemonic(), Mov | Add | Sub | Cmp | Test | And | Or | Xor)
            && !i.has_lock_prefix()
            && i.op0_kind() == OpKind::Register
            && matches!(register(i.op0_register()), Ok((_, _, 32)))
            && match i.op1_kind() {
                OpKind::Immediate32 | OpKind::Immediate8to32 => true,
                OpKind::Register => matches!(register(i.op1_register()), Ok((_, _, 32))),
                _ => false,
            }
    }).count();
    if count < 2 { return Ok(0); }
    let run = &instructions[..count];
    let mut live = 0x8d5u32;
    let mut needed = [false; 12];
    for (index, i) in run.iter().enumerate().rev() {
        // Machine::logic preserves AF, unlike add/sub.
        let writes = match i.mnemonic() {
            Mov => 0,
            Add | Sub | Cmp => 0x8d5,
            _ => 0x8c5,
        };
        needed[index] = live & writes != 0;
        live &= !writes;
    }
    let mut written = BTreeSet::new();
    source.push_str(&format!("if m.budget.saturating_sub(m.steps) >= {count} {{\n"));
    for (index, i) in run.iter().enumerate() {
        let dst = register(i.op0_register())?.0;
        let local = |r: usize| if written.contains(&r) { format!("r{r}") } else { format!("m.regs[{r}]") };
        let a = local(dst);
        let b = if i.op1_kind() == OpKind::Register {
            local(register(i.op1_register())?.0)
        } else { read(i, 1)? };
        let flags = needed[index];
        let value = match i.mnemonic() {
            Mov => b,
            Add if flags => format!("m.add({a},{b},32)"),
            Add => format!("{a}.wrapping_add({b})"),
            Sub | Cmp if flags => format!("m.sub({a},{b},32)"),
            Sub => format!("{a}.wrapping_sub({b})"),
            Cmp | Test if !flags => continue,
            op => {
                let symbol = match op { Xor => "^", Or => "|", _ => "&" };
                if flags { format!("m.logic({a}{symbol}{b},32)") }
                else { format!("{a}{symbol}{b}") }
            }
        };
        if matches!(i.mnemonic(), Cmp | Test) {
            source.push_str(&format!("{value};\n"));
        } else {
            source.push_str(&format!("let r{dst} = {value};\n"));
            written.insert(dst);
        }
    }
    for dst in written { source.push_str(&format!("m.regs[{dst}] = r{dst};\n")); }
    let last = run[count-1].ip32();
    source.push_str(&format!("m.steps += {count}; m.pc = {last};\n}} else {{\n"));
    for i in run {
        let (statement, _) = lower(i)?;
        source.push_str(&format!("m.tick({})?; {statement}\n", i.ip32()));
    }
    source.push_str("}\n");
    Ok(count)
}

fn generate_function(
    bytes: &[u8],
    function: &Function,
    entries: &BTreeSet<u32>,
) -> Result<(String, Vec<u32>)> {
    let raw = executable_bytes(
        bytes,
        u64::from(function.start),
        (function.end - function.start) as usize,
    )?;
    let decoder = Decoder::with_ip(32, raw, u64::from(function.start), DecoderOptions::NONE);
    let instructions = decoder.into_iter().collect::<Vec<_>>();
    if instructions.iter().any(Instruction::is_invalid)
        || instructions.last().map(Instruction::next_ip32) != Some(function.end)
    {
        return Err("Selected function interval does not decode completely".into());
    }
    let boundaries = instructions
        .iter()
        .map(Instruction::ip32)
        .collect::<BTreeSet<_>>();
    let mut heads = BTreeSet::from([function.start, function.end]);
    // Bounded indirect dispatch may select only decoded instruction boundaries.
    // Every selected target still resolves to a compiled block; unknowns fail.
    if instructions
        .iter()
        .any(|i| i.mnemonic() == Mnemonic::Jmp && i.op_kind(0) != OpKind::NearBranch32)
    {
        heads.extend(boundaries.iter().copied());
    }
    for i in &instructions {
        if condition(i.mnemonic()).is_some()
            || (i.mnemonic() == Mnemonic::Jmp && i.op_kind(0) == OpKind::NearBranch32)
        {
            let target = i.near_branch32();
            if !boundaries.contains(&target) && target != function.end {
                // A branch may enter another explicitly registered fragment. This
                // preserves the source frame and condition; unknown/interior
                // targets outside this decoded fragment are still rejected.
                if !entries.contains(&target) {
                    return Err(format!(
                        "Branch {:08x} -> {target:08x} leaves selected function interval",
                        i.ip32()
                    )
                    .into());
                }
            } else {
                heads.insert(target);
            }
            heads.insert(i.next_ip32());
        }
        if matches!(i.mnemonic(), Mnemonic::Call | Mnemonic::Ret) {
            heads.insert(i.next_ip32());
        }
    }
    // Native Settings hooks share the original title's font, texture lifecycle
    // and input handlers. Their stack/register contracts depend on these bodies.
    let settings_contract = match function.start {
        0x40e850 => Some(("7642328c7834a88567e7c266971ab0412d914884ddcbc0b118bf096a1375d8c5", &[][..])),
        0x46b900 => Some(("a04e93bade62787179c828e73beae6b01eff58eeeadebeeef76482bfe4f5d606", &[][..])),
        0x46bb90 => Some(("38931f7e0abcc20f611bfb36748cf80404ead4fb7241e043bc638293fe821e95", &[0x46bc84][..])),
        0x46c040 => Some(("5ecfe4afe5bfaa09ca419bbd11ecb8cd4026256f1242714f0d52fcce3535ca2d", &[0x46c074][..])),
        0x46c080 => Some(("bf2ddfd4e5a559bdc7d0064ae234338aeff4c2b42e5404fcc3f0bba21a8bfea2", &[0x46c13b][..])),
        0x46c170 => Some(("148d0580702bb45c906a7f9e3c4c8b07d8201bff3b0bb21c8a1c17c4acf86893", &[0x46c179][..])),
        _ => None,
    };
    if let Some((expected, extra_heads)) = settings_contract {
        if sha256(raw) != expected {
            return Err("Reviewed title Settings routine changed".into());
        }
        heads.extend(extra_heads.iter().copied());
    }
    let mut blocks: BTreeMap<u32, Vec<&Instruction>> = BTreeMap::new();
    let mut head = function.start;
    for i in &instructions {
        if heads.contains(&i.ip32()) {
            head = i.ip32();
        }
        blocks.entry(head).or_default().push(i);
    }
    let mut source=format!("// Group: {}. {}. Source start {:08x}.\n// Inputs: guest registers/flags, stack and mapped memory. Effects: explicit CPU/data changes and Flow.\n// Certainty: decoded source interval; semantic group/name is our descriptive label, not an original symbol.\n// Verification is bounded to documented differential cases; unsupported effects fail.\n// LOCAL GAME-DERIVED AOT CODE. DO NOT DISTRIBUTE.\n#![allow(unused_parens)]\nuse rbo_runtime::{{Machine,Flow,Result}};\n",function.group,function.name,function.start);
    for (address, block) in &blocks {
        // Inline the small list-scan and opcode-fetch successors into the
        // generated direct edges. Keep the loop and indirect dispatch intact.
        let graphics_routine = matches!(function.start,
            0x427020 | 0x4448d0 | 0x4461d0 | 0x43e730 | 0x442230 | 0x43fb10 | 0x43f830
            | 0x445ed0 | 0x446000 | 0x4460e0 | 0x447720 | 0x446740 | 0x401850
            | 0x4483e0 | 0x43af10 | 0x43b0a0 | 0x40fad0 | 0x440550 | 0x40d490 | 0x445a50 | 0x4470e0
            | 0x448a90 | 0x411490 | 0x4121f0 | 0x411070 | 0x40fa00 | 0x43ced0
            | 0x427d50 | 0x426d90 | 0x464c70 | 0x40fc00 | 0x426a50);
        if graphics_routine && block.len() <= 10 && hot_successors(*address).is_empty() {
            source.push_str("#[inline]\n");
        } else if block.len() <= 8 && matches!(*address,
            0x43be9c | 0x43bea4 | 0x43beae | 0x428b1a | 0x428b1c | 0x428b21 | 0x428b23
                | 0x428d2f | 0x428ada..=0x428b38 | 0x427b65..=0x427b7e
                | 0x4108b7..=0x4108c7
        ) {
            source.push_str("#[inline(always)]\n");
        }
        source.push_str(&format!("/// Compiled block at guest {:08x}; no decoder or original instructions at runtime.\npub fn b_{address:08x}(m:&mut Machine)->Result<Flow>{{\n",address));
        // Link whole small routines and bounded windows of larger ones.
        // Longer back edges stay in the function loop, never recursive calls.
        // Keep hand-reviewed links and special entry paths authoritative.
        let reviewed = hot_successors(*address);
        let mut direct = [0u32; 2];
        let mut used = 0;
        if reviewed.is_empty() && block_dispatch::uses_local_flow(function.start) {
            let last = block.last().unwrap();
            let mut add_edge = |target: u32| {
                // Keep forward chains bounded, including across the old 256-byte seams.
                let window = match function.start {
                    0x447720 | 0x446740 => 1024,
                    0x428aa0 | 0x427b60 => 128,
                    _ if graphics_routine => 512,
                    _ => 64,
                };
                // Link every decoded forward edge in the bounded hot routine.
                // Back edges still return to the local loop, keeping stack use bounded.
                let whole_hot_routine = matches!(function.start, 0x4483e0 | 0x4448d0 | 0x4461d0 | 0x446740 | 0x445ed0 | 0x446000 | 0x4460e0 | 0x447720 | 0x448a90 | 0x40fad0 | 0x464c70)
                    && function.end.saturating_sub(function.start) <= 2048;
                if target > *address && (whole_hot_routine || blocks.len() <= 16
                    || target / window == *address / window
                    || target / 64 == *address / 64
                    || (matches!(function.start, 0x4470e0 | 0x446740 | 0x43b0a0 | 0x401850
                        | 0x4448d0 | 0x4483e0 | 0x447720 | 0x447fd0 | 0x447d10 | 0x446350 | 0x445ed0 | 0x436010)
                        && target / 256 == *address / 256))
                    && blocks.contains_key(&target) && !direct[..used].contains(&target)
                {
                    direct[used] = target;
                    used += 1;
                }
            };
            if last.op_count() > 0 && last.op_kind(0) == OpKind::NearBranch32
                && (last.mnemonic() == Mnemonic::Jmp || condition(last.mnemonic()).is_some())
            {
                add_edge(last.near_branch32());
            }
            if !matches!(last.mnemonic(), Mnemonic::Jmp | Mnemonic::Ret | Mnemonic::Call) {
                add_edge(last.next_ip32());
            }
        }
        let links = if reviewed.is_empty() { &direct[..used] } else { reviewed };
        if *address == 0x428aa0 && raw.starts_with(&[0x81,0xec,4,1,0,0,0x56,0x8b,0xb4,0x24,0x0c,1,0,0,0x57])
            && [0x428aa6,0x428aa7,0x428aae,0x428aaf].iter().all(|pc| blocks.contains_key(pc)) {
            source.push_str("if m.try_fob_entry() { return Ok(Flow::Jump(0x428aaf)); }\n");
        }
        if function.start == 0x4448d0 && *address == 0x444929
            && raw.get(0x59..0x6d) == Some(&[0x8b,0x86,0x70,7,0,0,0x85,0xc0,0x74,0x2a,
                0x8b,0x86,0x68,7,0,0,0x85,0xc0,0x75,0x20][..])
            && [0x444933,0x44493d,0x44495d].iter().all(|pc| blocks.contains_key(pc)) {
            source.push_str("if let Some(next) = m.try_contact_filter() {
                if !m.link_block(next) { return Ok(Flow::Jump(next)); }
                return if next == 0x44493d { b_0044493d(m) } else { b_0044495d(m) };
            }\n");
        }
        if *address == 0x4448d0 && raw.starts_with(&[0x8b,0x44,0x24,4,0x83,0xec,0x10,
            0x8d,0x4c,0x24,8,0x57,0x50,0x51,0xe8,0x7d,0x75,0xff,0xff])
            && block.len() == 7 && block[6].code() == iced_x86::Code::Call_rel32_32
            && block[6].next_ip32() == 0x4448e3 {
            let call = block[6];
            source.push_str(&format!(
                "if m.try_record_scan_entry() {{ return Ok(Flow::Call{{target:{},return_to:{}}}); }}\n",
                call.near_branch32(), call.next_ip32()
            ));
        }
        let forward_node = function.start == 0x43be90 && *address == 0x43beae
            && sha256(executable_bytes(bytes, 0x43beae, 16)?)
                == "8794aad7d7363a2d6bd433b109e8c033a40807b9b2f0089e03ced69d25133428";
        if matches!((function.start, *address), (0x428aa0, 0x428ada) | (0x427b60, 0x427b60)) {
            let (length, expected, stack) = if *address == 0x427b60 {
                (30, "50bd5c387a51960297b28bc1411d205b25b3b900e696693693b7950ca140ce2c", true)
            } else {
                (31, "c04f1d05ecef9c9dc4f666a3b75163c9378fb396a118538d638a8cd6eb70ecc3", false)
            };
            if sha256(executable_bytes(bytes, u64::from(*address), length)?) != expected {
                return Err("Reviewed FOB opcode prefix changed".into());
            }
            // Resolve the live table entry first. Only fold the verified
            // ADD EAX,2 / MOV [ECX],EAX / CALL rel32 handlers. Preserve
            // checkpoints at all three heads, including short slices.
            if !stack {
                let mut arms = String::new();
                for (&head, _) in blocks.range(0x428b00..=0x428d1e) {
                    let offset = (head - function.start) as usize;
                    if raw.get(offset..offset+6) != Some(&[0x83,0xc0,2,0x89,1,0xe8][..])
                        || !blocks.contains_key(&(head+3)) { continue; }
                    let Some(call) = blocks.get(&(head+5)).and_then(|b| b.first()) else { continue };
                    if call.code() != iced_x86::Code::Call_rel32_32 || call.next_ip32() != head+10 {
                        continue;
                    }
                    arms.push_str(&format!("{head} => {},\n",call.near_branch32()));
                }
                source.push_str(&format!("if let Some(next) = m.try_fob_opcode::<false>() {{
                    if next != 0x428af9 || !m.link_block(next) {{ return Ok(Flow::Jump(next)); }}
                    let head = match b_00428af9(m)? {{
                        Flow::Jump(head) => head,
                        other => return Ok(other),
                    }};
                    let target = match head {{
                        {arms}
                        _ => return Ok(Flow::Jump(head)),
                    }};
                    if !m.link_block(head) {{ return Ok(Flow::Jump(head)); }}
                    m.tick(head)?;
                    m.regs[0] = m.add(m.regs[0], 2, 32);
                    if !m.link_block(head + 3) {{ return Ok(Flow::Jump(head + 3)); }}
                    m.tick(head + 3)?;
                    m.memory.write32(m.regs[1], m.regs[0])?;
                    if !m.link_block(head + 5) {{ return Ok(Flow::Jump(head + 5)); }}
                    m.tick(head + 5)?;
                    return Ok(Flow::Call {{target, return_to: head + 10}});
                }}\n"));
            } else {
            let jump = if stack { 0x427b7e } else { 0x428af9 };
            if blocks.get(&jump).is_some_and(|b| b.len() == 1 && b[0].code() == iced_x86::Code::Jmp_rm32) {
                source.push_str(&format!("if let Some(next) = m.try_fob_opcode::<{stack}>() {{
                    if next == {jump} && m.link_block(next) {{ return b_{jump:08x}(m); }}
                    return Ok(Flow::Jump(next));
                }}\n"));
            } else {
                source.push_str(&format!("if let Some(next) = m.try_fob_opcode::<{stack}>() {{ return Ok(Flow::Jump(next)); }}\n"));
            }
            }
        }
        if !links.is_empty() {
            let extra = if forward_node { ", linked_backedge: bool" } else { "" };
            source.push_str(&format!("#[inline(always)]\nfn step(m:&mut Machine{extra})->Result<Flow>{{\n"));
        }
        if forward_node {
            source.push_str("if let Some(next) = m.try_entity_link_walk() { return Ok(Flow::Jump(next)); }\n");
        }
        if *address == 0x4342a0 && sha256(raw) != "a9974a01068f68630a7131205160fd9cab96c9b2c3a654e46be9d180ebbc6d41" {
            return Err("Stage 7 counter tail changed at 004342A0".into());
        }
        if *address == 0x40f680 && block.len() == 9
            && sha256(raw) == "d526293a918ba9810a64aaef15be6067507dcaf0d14b0b6a8053f8fb7b8b9958" {
            source.push_str("if m.try_identity_copy() {return Ok(Flow::Return(0));}\n");
        }
        if *address == 0x4109a6 && block.len() == 15
            && sha256(executable_bytes(bytes, 0x4109a6, 58)?) == "e1cac27219273cc28e78ff7f0212d4ea697c2cafb82d2762e96b37414316bc15" {
            source.push_str("if m.try_rotation_finish() {return Ok(Flow::Return(0));}\n");
        }
        if function.start==0x47010c&&*address==0x47010c{
            if block.len()!=16||block[15].next_ip32()!=0x470133||sha256(executable_bytes(bytes,0x47010c,0x27)?)!="d0a2aca68648a0ae9d5cbfae1b276d4a64d4f797fc0c60f28b64096cdfa3148c"{return Err("Reviewed truncate conversion frame changed".into());}
            source.push_str("if let Some(next) = m.try_truncate_return() { return Ok(Flow::Jump(next)); }\n");
            let pcs=block.iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            source.push_str(&format!("// Checked source conversion frame; same FISTP64 arithmetic and scalar fallback.\nif m.try_truncate_i64_frame(&[{pcs}])? {{return Ok(Flow::Return(0));}}\n"));
        }
        if function.start == 0x449080 && *address == 0x44908f {
            if sha256(executable_bytes(bytes, 0x44908f, 0x29)?) != "2c8914c8c2a9e93104a978024019b4ad61b8fa90496da4adb248500de95a1509" {
                return Err("Reviewed reciprocal-depth loop changed".into());
            }
            source.push_str("if let Some(next) = m.try_render_reciprocal_depth() { return Ok(Flow::Jump(next)); }\n");
        }
        if function.start == 0x4461d0 && *address == 0x4461f6 {
            if sha256(executable_bytes(bytes, 0x4461f6, 0x54)?) != "1addc3f5cfa6f4617c933e0281e8ba70afd7debd08e4666aa6e41bbe7437ee3e" {
                return Err("Reviewed render-record collection changed".into());
            }
            source.push_str("if let Some(next) = m.try_collect_render_records() { return Ok(Flow::Jump(next)); }\n");
        }
        if function.start == 0x4461d0 && *address == 0x446260 {
            if sha256(executable_bytes(bytes, 0x446257, 0x8e)?) != "31f7d5a2581b74186de296d4c1fa7cc3e23d91907ec7f6770d9f26f6eaaaa40f" {
                return Err("Reviewed render-record sort changed".into());
            }
            source.push_str("if let Some(next) = m.try_sort_render_records() { return Ok(Flow::Jump(next)); }\n");
        }
        if function.start == 0x446740 && *address == 0x44690b {
            if block.len() != 9 || block[8].next_ip32() != 0x446928
                || sha256(executable_bytes(bytes,0x44690b,29)?) != "14dd7601f3337448882a27338763b69f5de24848b86b778a46dc9870eecf6cfd" {
                return Err("Reviewed vertex offset loop changed".into());
            }
            source.push_str("while let Some(next) = m.try_vertex_offset() { if next != 0x44690b || !m.link_block(next) { return Ok(Flow::Jump(next)); } }\n");
        }
        if function.start==0x40f7a0&&*address==0x40f7b5{
            if block.len()!=35||block[34].next_ip32()!=0x40f81a||sha256(executable_bytes(bytes,0x40f7b5,0x65)?)!="b84dc5cff5c90e1b01cae666ca33fc63f451c0bca73dd75e26d24726daa88caf"{return Err("Reviewed vertex depth block changed".into());}
            let operand=|i:&Instruction|->Result<u8>{
                let(base,limit)=match i.memory_base(){Register::EDX=>(0,12),Register::EAX=>(16,60),_=>return Err("Vertex depth operand base changed".into())};
                let offset=i.memory_displacement32();
                if i.memory_index()!=Register::None||offset>=limit||offset%4!=0{return Err("Vertex depth operand span changed".into());}Ok(base+(offset/4)as u8)
            };
            let mut expressions=Vec::new();
            for start in[1usize,11,21]{
                let pairs=[(0,1),(2,3),(5,6)].into_iter().map(|(a,b)|Ok(format!("[{},{}]",operand(block[start+a])?,operand(block[start+b])?))).collect::<Result<Vec<_>>>()?;
                expressions.push(format!("[{}]",pairs.join(",")));
            }
            let pcs=block.iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            source.push_str(&fixed_matrix_plan(3, 3, &expressions));
            // Includes both depth branches, projection and the final backedge.
            if sha256(executable_bytes(bytes,0x40f7b5,0xf8)?) == "75ed09c514e88244d93149f6b68e0c02fa657522d656a7dea3a5c4b1aacf6bc7" {
                source.push_str("while let Some(next) = m.try_vertex_group() { if next != 0x40f7b5 || !m.link_block(next) { return Ok(Flow::Jump(next)); } }\n");
            }
            source.push_str(&format!("// Checked ordered vertex depth batch; complete source fallback retained.\nif m.try_vertex_depth32(&[{pcs}],&FixedOrder,10695488,4694656)? {{return Ok(Flow::Jump(if m.flags&64!=0 {{0x40f822}}else{{0x40f81a}}));}}\n"));
        }
        // Generate a local type so the numeric kernel can use constant offsets.
        // The vertex and matrix routines derive their plans from checked bytes.
        fn fixed_matrix_plan(rows: usize, terms: usize, expressions: &[String]) -> String {
            let ty = format!("[[[u8;2];{terms}];{rows}]");
            format!("const ORDER: {ty} = [{}];\nstruct FixedOrder;\nimpl rbo_runtime::x87::MatrixPlan<{rows},{terms}> for FixedOrder {{\nconst FIXED: Option<{ty}> = Some(ORDER);\n#[inline(always)] fn indices(&self) -> &{ty} {{ &ORDER }}\n}}\n", expressions.join(","))
        }
        if function.start==0x410590&&*address==0x410590{
            // Affine3x3 portion with source four-word row strides. Derive every
            // ordered term and protect the entire routine through its RET.
            if block.len()!=85||block[84].next_ip32()!=0x410677||sha256(executable_bytes(bytes,0x410590,0xe7)?)!="b092b9c6aac9a0692a770152ad500f58daa70d94df18ce5fcaf9c9814ebfbed0"{return Err("Reviewed ordered affine routine changed".into());}
            let operand=|i:&Instruction|->Result<u8>{
                let base=match i.memory_base(){Register::EAX=>0,Register::ECX=>16,_=>return Err("Affine operand base changed".into())};
                let offset=i.memory_displacement32();
                if i.memory_index()!=Register::None||offset>=44||offset%4!=0||offset%16==12{return Err("Affine operand span changed".into());}
                Ok(base+(offset/4)as u8)
            };
            let mut expressions=Vec::new();
            for n in 0..9{
                let start=3+n*9;let expression=&block[start..start+9];
                if dot_expression(expression)?.is_none_or(|(count,_)|count!=9)||expression[8].memory_base()!=Register::EDX||expression[8].memory_displacement32()!=((n/3*4+n%3)*4)as u32{return Err("Affine expression order changed".into());}
                let pairs=[(0,1),(2,3),(5,6)].into_iter().map(|(a,b)|Ok(format!("[{},{}]",operand(expression[a])?,operand(expression[b])?))).collect::<Result<Vec<_>>>()?;
                expressions.push(format!("[{}]",pairs.join(",")));
            }
            let pcs=block.iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            source.push_str(&fixed_matrix_plan(9, 3, &expressions));
            source.push_str(&format!("// Checked disjoint affine batch; complete ordered source fallback retained.\nif let Some(next)=m.try_affine3x3_return(&[{pcs}],&FixedOrder)? {{return Ok(Flow::Jump(next));}}\n"));
        }
        if function.start==0x4101d0&&*address==0x4101d0{
            // Protect the complete reviewed matrix routine, including all
            // source product orders. Never substitute a reassociated multiply.
            if block.len()!=196||function.end!=0x4103e4||sha256(raw)!="39e55127ecddc5426d358c7d7f4d4c6e9008e2ab7e6a9f73d894819708888660"{return Err("Reviewed ordered matrix routine changed".into());}
            let operand=|i:&Instruction|->Result<u8>{
                let base=match i.memory_base(){Register::EAX=>0,Register::ECX=>16,_=>return Err("Matrix operand base changed".into())};
                let offset=i.memory_displacement32();
                if i.memory_index()!=Register::None||offset>=64||offset%4!=0{return Err("Matrix operand span changed".into());}
                Ok(base+(offset/4)as u8)
            };
            let mut expressions=Vec::new();
            for n in 0..16{
                let start=3+n*12;let expression=&block[start..start+12];
                if dot_expression(expression)?.is_none_or(|(count,_)|count!=12)||expression[11].memory_base()!=Register::EDX||expression[11].memory_displacement32()!=n as u32*4{return Err("Matrix expression order changed".into());}
                let pairs=[(0,1),(2,3),(5,6),(8,9)].into_iter().map(|(a,b)|Ok(format!("[{},{}]",operand(expression[a])?,operand(expression[b])?))).collect::<Result<Vec<_>>>()?;
                expressions.push(format!("[{}]",pairs.join(",")));
            }
            let pcs=block.iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            source.push_str(&fixed_matrix_plan(16, 4, &expressions));
            source.push_str(&format!("// Checked disjoint matrix batch; complete ordered source fallback retained.\nif let Some(next)=m.try_matrix4x4_return(&[{pcs}],&FixedOrder)? {{return Ok(Flow::Jump(next));}}\n"));
        }
        if function.start==0x4370d0&&*address==0x43721a {
            // Group: configurable keyboard scan. Guard BOTH the complete loop
            // and its pure getter; preserve scalar fault/budget fallback.
            if sha256(executable_bytes(bytes,0x43721a,0x2d)?)!="2d49cce24e5a26c8abc17111351ce897c31b3eec109d35feb09ebe2317c11a80" || sha256(executable_bytes(bytes,0x416670,0x12)?)!="335f805bddc954749b5cc5eee02daefb251c66dd0406f9ad94e910c2c4dac375" {return Err("Reviewed keyboard mask loop changed".into());}
            source.push_str("// Checked configurable keyboard batch; complete source fallback retained.\nif let Some(next)=m.try_keyboard_mask_scan(){return Ok(Flow::Jump(next));}\n");
        }
        // Reviewed source metadata, not a replacement implementation: guard
        // the exact pure loop shape before emitting a generic checked scan.
        // The host clock and counter comparison still run on every call.
        if function.start == 0x45f930 && *address == 0x45f936
            && sha256(executable_bytes(bytes, 0x45f936, 38)?) == "aad50634e69196de33d825c026bf7536644c8152f840159601c2e7835c160429" {
            source.push_str("if m.try_counter_args() { return Ok(Flow::Call { target: 0x45f9c0, return_to: 0x45f95c }); }\n");
        }
        if function.start == 0x45f9c0 && *address == 0x45f9c0
            && sha256(executable_bytes(bytes, 0x45f9c0, 17)?) == "7b6666686e5e8d87b73e9cf45fcd33965554bca87dd1f5535ce23eddddbc979b" {
            source.push_str("if let Some(next) = m.try_counter_entry() { return Ok(Flow::Jump(next)); }\n");
        }
        if function.start == 0x45f9c0 && *address == 0x45f9da {
            // Byte guard covers the prefix and both adjacent branches.
            let expected = [0x8b, 0x74, 0x24, 0x10, 0x8b, 0x54, 0x24, 0x14,
                0x8b, 0xce, 0x8b, 0xc2, 0x03, 0xcb, 0x13, 0xc7, 0x3b, 0xd0,
                0x7c, 0x2d, 0x7f, 0x04, 0x3b, 0xf1, 0x76, 0x27];
            if executable_bytes(bytes, 0x45f9da, expected.len())? == expected {
                source.push_str("if let Some(next)=m.try_counter_interval_compare(){return Ok(Flow::Jump(next));}\n");
            }
        }
        if function.start == 0x414590 {
            // Only replace complete, reviewed channel loops. All scalar blocks
            // remain available for partial budgets, faults and alternate entry.
            let table = match *address {
                0x414608 => Some((0, 0x22, "880a02e48ae44d8e5b3072c98d521a71d64dd76b7565131d2f585dcffa3b1725")),
                0x414685 => Some((1, 0x25, "2ad8cfb18d40287c30d0a349c89a6597654f64e3c5ee9ba4e6de9eb36dabd9a6")),
                0x414707 => Some((2, 0x25, "3b7a1754f837a6f69f7b4f043bf298c45d7de1716ce3c87136f99566d19d402e")),
                0x41478f => Some((3, 0x2f, "4e6e8e8264c8e5f24ad23136027266fadb0efca6161b8c15a4be8b3d6b001310")),
                _ => None,
            };
            if let Some((channel, len, signature)) = table {
                if sha256(executable_bytes(bytes, u64::from(*address), len)?) == signature {
                    source.push_str(&format!("if let Some(next)=m.try_channel_table({channel}){{return Ok(Flow::Jump(next));}}\n"));
                }
            }
        }
        if function.start==0x4123c0&&*address==0x412531{
            if sha256(executable_bytes(bytes,4269361,60)?)!="b1c97c0a4bc457ad8b9583c2c579506062d7c62f543edf0d04e557770fb025ae"||sha256(executable_bytes(bytes,4268656,21)?)!="decd3f604f10df9c89d80f1fba136d8e7b49dbea7c4a847851fd1fe9030be9f4"||sha256(executable_bytes(bytes,4268677,60)?)!="f645ffce56862c128f0b14183510f18a7a04ff64018d0e46cd534e5ff95a94b4"||sha256(executable_bytes(bytes,4268737,74)?)!="659101423322caedaeb48a58707560fdd53d4e941f1f9b7eb97b48612ad547c7"||sha256(executable_bytes(bytes,4269421,89)?)!="8ca139e3b84371bc01272c4bb7b00bdc44591481df8011c0203dab5fd578be10"{return Err("Reviewed image blit row changed".into());}
            // Include both explicit-alpha branches and the four dispatch entries.
            if sha256(executable_bytes(bytes,0x41230b,0xa9)?)!="861d30cccf5aa30159b8565c0d60db32ec6f2e7cd25dad905cd6b06f788893a6" {
                return Err("Reviewed alpha plane conversion changed".into());
            }
            source.push_str("if m.try_blit_row16(){return Ok(Flow::Jump(0x412531));}\nif m.try_blit_pixel_args(){return Ok(Flow::Call{target:0x412270,return_to:0x41256d});}\n");
        }
        if function.start==0x4123c0 && *address==0x41256d {
            if sha256(executable_bytes(bytes,0x41256d,89)?)!="8ca139e3b84371bc01272c4bb7b00bdc44591481df8011c0203dab5fd578be10" {
                return Err("Reviewed image pixel store changed".into());
            }
            source.push_str("if let Some(next)=m.try_blit_pixel_store(){return Ok(Flow::Jump(next));}\n");
        }
        if function.start==0x412710&&*address==0x412897 {
            if sha256(executable_bytes(bytes,0x412897,59)?)!="985828786898d8c18938862da335069767bfefc67e916ab73bd49aa1720b24d1"||sha256(executable_bytes(bytes,0x412610,23)?)!="b3832132c5ef8c6cfff673d39542ebbad0df2d0ebaae31be26a9bbbc95c4a4a0"||sha256(executable_bytes(bytes,0x412627,59)?)!="0b47505377edb225d53c5ae91df24542aed89a7cd11bd241fd9dce6711e06272"||sha256(executable_bytes(bytes,0x4128d2,91)?)!="dd0f0e77ff83c5258e95362f55460369b251626aebd26ee95cbeef9a294a778e" {return Err("Reviewed upload row changed".into());}
            source.push_str("// CheckedRGBA32 to source16-bit lookup row; final pixel retains scalarCPU state.\nif m.try_upload_row16(){return Ok(Flow::Jump(0x412897));}\n");
        }
        if function.start==0x4370d0&&*address==0x437191 {
            if executable_bytes(bytes,0x437191,28)?!=[139,13,12,192,215,0,141,20,51,139,68,144,200,80,232,204,244,253,255,133,192,161,248,191,215,0,116,26] || executable_bytes(bytes,0x416670,18)?!=[139,65,32,139,76,36,4,138,4,8,37,128,0,0,0,194,4,0] {return Err("Reviewed binding key poll changed".into());}
            source.push_str("// Checked live key poll, preserving call stack and flags.\nif let Some(next)=m.try_binding_key(){return Ok(Flow::Jump(next));}\n");
        }
        if function.start==0x4370d0&&*address==0x437162{
            if sha256(executable_bytes(bytes,0x437162,118)?)!="b597ff46f014ad775e955b87d898b1d8c3c856ce8f523f49d8b204c9c1911cbb"{return Err("Reviewed inactive keyboard run changed".into());}
            source.push_str("if let Some(next)=m.try_inactive_bindings(){return Ok(Flow::Jump(next));}\n");
            let head=[0x8b,0x4c,0x24,0x10,0x8b,0x0c,0x01,0x83,0xe9,0x00,0x74,0x59];
            let tail=[0x8b,0x54,0x24,0x10,0x46,0x83,0xc2,0x04,0x83,0xfe,0x0e,0x89,0x54,0x24,0x10,0x7c,0x8a];
            if executable_bytes(bytes,0x437162,head.len())?!=head||executable_bytes(bytes,0x4371c7,tail.len())?!=tail{return Err("Reviewed zero-tag input loop changed".into());}
            source.push_str("// Checked inactive binding run; active keys keep original scalar behavior.\nif let Some(next)=m.scan_zero_u32_tags(m.regs[0],m.regs[4].wrapping_add(16),6,1,2,14,0x4371d6,0x437162,0x4371d8){return Ok(Flow::Jump(next));}\n");
        }
        if *address==0x412a79{
            if sha256(executable_bytes(bytes,0x412a79,65)?)!="02dfcf0edf450d66949febbc7b9c7ef76af4cf9a14de91a855c7a1f5a02be477"{return Err("Reviewed direct packing row changed".into());}
            source.push_str("if m.try_direct_pack_row16(){return Ok(Flow::Jump(0x412a79));}\n");
        }
        if function.start==0x45ca90&&*address==0x45cab6 {
            // Exact reviewed bytes include every read/write and branch in both
            // scalar blocks. Mismatches reject generation rather than guessing.
            let expected_head=[0x8b,0x0d,0x84,0xa5,0x69,0x02,0x33,0xff,0x03,0xf1,0x39,0x5e,0x08,0x0f,0x8e,0xbd,0x00,0x00,0x00];
            let expected_tail=[0x8b,0x4c,0x24,0x14,0x8b,0x74,0x24,0x18,0x41,0x83,0xc6,0x20,0x3b,0xc8,0x89,0x4c,0x24,0x14,0x89,0x74,0x24,0x18,0x0f,0x8c,0x14,0xff,0xff,0xff];
            if executable_bytes(bytes,0x45cab6,expected_head.len())?!=expected_head||executable_bytes(bytes,0x45cb86,expected_tail.len())?!=expected_tail{return Err("Reviewed empty-record loop bytes changed".into());}
            if executable_bytes(bytes,0x45cb81,5)?!=[0xa1,0x80,0xa5,0x69,0x02]{return Err("Reviewed row-limit reload changed".into());}
            let expected_slot = [0x8b, 0x56, 0x0c, 0x8b, 0x04, 0xba, 0x83, 0xf8,
                0xff, 0x0f, 0x84, 0x9d, 0x00, 0x00, 0x00];
            if executable_bytes(bytes, 0x45cac9, expected_slot.len())? != expected_slot {
                return Err("Reviewed first live slot bytes changed".into());
            }
            source.push_str("if let Some(next)=m.try_frame_record_head(){return Ok(Flow::Jump(next));}\n");
        }
        if function.start==0x45ca90&&*address==0x45cac9 {
            use iced_x86::Register::*;
            let tail=blocks.get(&0x45cb75).ok_or("Missing scan tail")?;
            let shape=block.len()==4&&tail.len()==4
                &&block.iter().map(|i|i.mnemonic()).eq([Mnemonic::Mov,Mnemonic::Mov,Mnemonic::Cmp,Mnemonic::Je])
                &&tail.iter().map(|i|i.mnemonic()).eq([Mnemonic::Mov,Mnemonic::Inc,Mnemonic::Cmp,Mnemonic::Jl])
                &&block[0].op0_register()==EDX&&block[0].memory_base()==ESI&&block[0].memory_displacement32()==12
                &&block[1].op0_register()==EAX&&block[1].memory_base()==EDX&&block[1].memory_index()==EDI&&block[1].memory_index_scale()==4&&block[1].memory_displacement32()==0
                &&block[2].op0_register()==EAX&&block[2].immediate8to32()==-1
                &&block[3].near_branch32()==0x45cb75
                &&tail[0].op0_register()==EAX&&tail[0].memory_base()==ESI&&tail[0].memory_displacement32()==8
                &&tail[1].op0_register()==EDI&&tail[2].op0_register()==EDI&&tail[2].op1_register()==EAX
                &&tail[3].near_branch32()==*address;
            if !shape{return Err("Reviewed empty-slot loop shape changed".into());}
            source.push_str("if let Some(next)=m.try_frame_slot(){return Ok(Flow::Jump(next));}\n");
        }
        if function.start == 0x428aa0 && *address == 0x428d2c {
            source.push_str("// Approved FOB lifetime correction: stop a destroyed context before another bytecode fetch.\nrbo_runtime::compatibility::stop_destroyed_fob_context(m)?;\n");
        }
        // Only fuse the reviewed rotation setup. Keep REP MOVSD and the
        // remaining x87 operations in their original instruction stream.
        let rotation = *address == 0x4108cd && block.len() > 35
            && block[35].ip32() == 0x410979
            && sha256(executable_bytes(bytes, 0x4108cd, 0xac)?)
                == "b4c3812d27b96a5edf7799dbbbb5969e4ff6fb274649a7f65d79961d4ed4bf72";
        if rotation && block.len() == 42 && sha256(executable_bytes(bytes, 0x4108cd, 0xc5)?)
            == "43cea722a36364e87a9a7ee2490398148a378c1233f3caa16a3091fa96639858" {
            source.push_str("if m.try_rotation_call()? { return Ok(Flow::Call { target: 0x410590, return_to: 0x410992 }); }\n");
        }
        if rotation {
            source.push_str("if !m.try_rotation_tables()? {\n");
        }
        let scratch_affine=function.start==0x410430&&*address==0x410430;
        if scratch_affine{
            // Group: source scratch3x3 matrix. Keep the complete original
            // destination-copy suffix and scalar prefix as authoritative fallback.
            if block.len()<=84||block[84].ip32()!=0x410532||sha256(executable_bytes(bytes,0x410430,0x102)?)!="c8602742355097f992b64b5071251a4763d630d0e18df496651a81a294a5011a"{return Err("Reviewed scratch affine prefix changed".into());}
            let operand=|i:&Instruction|->Result<u8>{
                let base=match i.memory_base(){Register::EAX=>0,Register::ECX=>16,_=>return Err("Scratch affine operand base changed".into())};
                let offset=i.memory_displacement32();
                if i.memory_index()!=Register::None||offset>=44||offset%4!=0||offset%16==12{return Err("Scratch affine operand span changed".into());}
                Ok(base+(offset/4)as u8)
            };
            let loads:Vec<_>=block[..84].iter().filter(|i|matches!(i.mnemonic(),Mnemonic::Fld|Mnemonic::Fmul)).collect();
            let stores:Vec<_>=block[..84].iter().filter(|i|i.mnemonic()==Mnemonic::Fstp).collect();
            if loads.len()!=54||stores.len()!=9{return Err("Scratch affine expressions changed".into());}
            let mut expressions=Vec::new();
            for n in 0..9{
                if stores[n].memory_base()!=Register::None||stores[n].memory_displacement32()!=0x808ccc+((n/3*4+n%3)*4)as u32{return Err("Scratch affine store changed".into());}
                let pairs=(0..3).map(|j|Ok(format!("[{},{}]",operand(loads[n*6+j*2])?,operand(loads[n*6+j*2+1])?))).collect::<Result<Vec<_>>>()?;
                expressions.push(format!("[{}]",pairs.join(",")));
            }
            let pcs=block[..84].iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
            source.push_str(&fixed_matrix_plan(9, 3, &expressions));
            source.push_str(&format!("// Checked scratch affine prefix; complete source fallback and copy suffix retained.\nif !m.try_scratch_affine3x3(&[{pcs}],&FixedOrder)? {{\n"));
        }
        let paired_source = function.start == 0x40f6c0 && *address == 0x40f74d;
        if paired_source {
            if block.len() != 21 || block[20].ip32() != 0x40f789
                || sha256(executable_bytes(bytes, 0x40f74d, 0x3c)?)
                    != "1c418c9bcadad13e29161784b26665b326c97dc9b35e4926fc6593a6ef9d0542"
            {
                return Err("Reviewed source projection block changed".into());
            }
            source.push_str("if !m.try_project_source_xy32(8429224,10670164)? {\n");
        }
        // Both individual signatures are verified by the axis lowerer below.
        let translated = function.start == 0x40f7a0 && *address == 0x40f825
            && block.len() > 40 && block[40].ip32() == 0x40f8a7
            && sha256(executable_bytes(bytes, 0x40f825, 0x82)?)
                == "05c3a2d2a1347aba09e2a2e296bde4390485d99256ea0c885cf7ad2d81f9bf0d";
        if translated {
            source.push_str("if !m.try_project_translated32(8429224,10670164,10695488) {\n#[cold]\n#[inline(never)]\nfn scalar_axes(m:&mut Machine)->Result<()>{\n");
        }
        if function.start == 0x4109e0 && *address == 0x4109e0 && block.len() == 41
            && sha256(executable_bytes(bytes, 0x4109e0, 0xaf)?)
                == "85937b124d579da6a1951ed2bfecc89ae9aee63a135cde6b9ab728441ecb9bbd" {
            source.push_str("if m.try_angle_matrices() { return Ok(Flow::Call { target: 0x410430, return_to: 0x410a8f }); }\n");
        }
        let paired_axes = function.start == 0x40f7a0 && *address == 0x40f825
            && block.len() >= 20 && block[11].ip32() == 0x40f845
            && block[19].ip32() == 0x40f862;
        if paired_axes {
            source.push_str("if !m.try_project_xy32(8429224,10670164,10695488)? {\n");
        }
        let paired_offsets = paired_axes && block.len() >= 40
            && block[21].ip32() == 0x40f866 && block[31].ip32() == 0x40f889
            && block[39].ip32() == 0x40f8a5;
        // Keep the large scalar instruction streams out of the checked kernels.
        if matches!((function.start, *address), (0x4101d0, 0x4101d0) | (0x410590, 0x410590)
            | (0x40f7a0, 0x40f7b5) | (0x47010c, 0x47010c)) {
            source.push_str("scalar(m)\n}\n#[cold]\n#[inline(never)]\nfn scalar(m:&mut Machine)->Result<Flow>{\n");
        }
        let mut terminated = false;
        // Scene traversal prologue. Keep the recursive edge on the dispatcher.
        if function.start == 0x4483e0 && *address == function.start && block.len() == 7
            && raw.get(..25) == Some(&[0x81,0xec,0x88,0,0,0,0x53,0x56,0x8b,0xb4,0x24,
                0x94,0,0,0,0x33,0xdb,0x3b,0xf3,0x0f,0x84,0x95,3,0,0][..]) {
            source.push_str("if let Some(next) = m.try_scene_entry() {
                return Ok(Flow::Jump(next));
            }\n");
        }
        // 004483F9 saves EBP/EDI and passes node + 992 to the next call.
        // Only merge the two blocks when the intervening boundary is open.
        if function.start == 0x4483e0 && *address == 0x4483f9 && block.len() == 3
            && blocks.get(&0x448400).is_some_and(|b| b.len() == 3 && b[2].near_branch32() == 0x440dc0)
            && raw.get(25..44) == Some(&[0x55,0x57,0xbd,1,0,0,0,0x8d,0x86,0xe0,3,0,0,
                0x50,0xe8,0xb4,0x89,0xff,0xff][..]) {
            source.push_str("if m.try_scene_argument() { return Ok(Flow::Call{target:0x440dc0,return_to:0x44840c}); }\n");
        }
        // Only fuse the verified two loads and pushes followed by CALL 0043AF10.
        // Keep the scalar path for split blocks, faults and partial budgets.
        if function.start == 0x43b0a0 && *address == 0x43b0a6 && block.len() == 5
            && raw.get(6..21) == Some(&[0x8b,0x44,0x24,0x0c,0x8b,0x74,0x24,0x08,
                0x50,0x56,0xe8,0x5b,0xfe,0xff,0xff][..]) {
            source.push_str("if m.try_transform_call_args() {
                m.tick(0x43b0b0)?;
                return Ok(Flow::Call { target: 0x43af10, return_to: 0x43b0b5 });
            }\n");
        }
        let scalar_start = source.len();
        let mut cursor=0;
        // Fuse only exact reviewed prefixes. Split entries and short budgets
        // retain the original instruction-by-instruction fault boundaries.
        let (prefix, count): (&[u8], usize) = match *address {
            0x447720 => (&[0x81,0xec,8,3,0,0,0x53,0x55,0x8b,0xac,0x24,0x14,3,0,0,
                0x56,0x8b,0xb4,0x24,0x1c,3,0,0,0x57], 7),
            0x446740 => (&[0x81,0xec,0xa4,1,0,0,0x53,0x55,0x56,0x57,0x68,0xf4,1,0,0,
                0x6a,0,0x6a,0], 8),
            0x401850 => (&[0xa1,0x24,0x40,0x49,0,0x81,0xec,0xbc,1,0,0,0x56,0x33,0xf6,0x3b,0xc6], 5),
            _ => (&[], 0),
        };
        if count > 0 && *address == function.start && raw.starts_with(prefix)
            && block.len() >= count && block[count-1].next_ip32() == *address + prefix.len() as u32 {
            source.push_str(&format!("if !m.try_graphics_entry::<{address}>() {{
"));
            for instruction in &block[..count] {
                let (statement, _) = lower(instruction)?;
                source.push_str(&format!("m.tick({})?;
{statement}
", instruction.ip32()));
            }
            source.push_str("}
");
            cursor = count;
        }
        if function.start == 0x447720 && *address == 0x447720 && cursor == 7
            && block.len() == 14 && block[7].ip32() == 0x447738
            && raw.get(24..54) == Some(&[0x8b,0x8d,0xec,7,0,0,0xc7,0x44,0x24,0x10,0,0,0,0,
                0x0f,0xbf,0x46,0x30,0x83,0xc1,0x44,0x8b,0x44,0x81,0x10,0x83,0xf8,0xff,0x75,0x0d][..]) {
            source.push_str("if let Some(next)=m.try_draw_record(){return Ok(Flow::Jump(next));}\n");
        }
        if function.start == 0x446740 && block.len() == 4 && matches!(*address,0x446758|0x446768) {
            let first = *address == 0x446758;
            let offset = (*address-function.start) as usize;
            let expected:&[u8] = if first { &[0x8b,0xb4,0x24,0xc4,1,0,0,0x8b,0x46,0x50,0x50,0xe8,0xc8,0xc4,0xfc,0xff] }
                else { &[0x8b,0x4e,0x54,0x8b,0xf8,0x51,0xe8,0xbd,0xc4,0xfc,0xff] };
            let ret = block[3].next_ip32();
            if raw.get(offset..offset+expected.len()) == Some(expected) && block[3].near_branch32()==0x412c30 {
                source.push_str(&format!("if m.try_draw_argument::<{first}>() {{return Ok(Flow::Call{{target:0x412c30,return_to:{ret}}});}}\n"));
            }
        }
        const RECORD_TAIL: &[u8] = &[
                    0x89,0x84,0x24,0x80,0,0,0,0x8d,0x54,0x24,0x20,0x89,0x8c,0x24,0x84,0,0,0,
                    0x8d,0x44,0x24,0x18,0x52,0x8b,0x56,0x60,0x8d,0x4c,0x24,0x58,0x50,0x51,
                    0x56,0x52,0x89,0x7c,0x24,0x5c,0xc7,0x44,0x24,0x2c,0,0,0x80,0x3f
                ];
        let mut batch_record = false;
        let fields: Option<(&[u8], usize, &str)> = match (function.start, *address) {
            (0x447720, 0x447763) => Some((&[
                0x8d,0x14,0x40,0xc1,0xe2,3,0x2b,0xd0,0x8b,0x81,0xb0,0x0f,0,0,
                0x8b,0x0e,0xc7,0x44,0x24,0x20,0,0,0x80,0x3f,0x8d,0x3c,0x90,
                0x8b,0x56,4,0x8b,0x46,12,0x89,0x4c,0x24,0x5c,0x8b,0x4e,16,
                0x89,0x54,0x24,0x60], 12, "m.try_record_fields()")),
            (0x446740, 0x446773) => Some((&[
                0xdb,0x46,0x2c,0x8b,0x56,0x78,0x8b,0x4e,0x7c,0x89,0x54,0x24,0x28,
                0x8b,0x96,0x80,0,0,0], 5, "m.try_actor_fields()?")),
            _ => None,
        };
        if let Some((signature, count, kernel)) = fields {
            let offset = (*address - function.start) as usize;
            if cursor == 0 && block.len() >= count && raw[offset..].starts_with(signature)
                && block[count-1].next_ip32() == *address + signature.len() as u32 {
                batch_record = function.start == 0x447720 && *address == 0x447763
                    && count == 12 && block.len() >= 25 && block[12].ip32() == 0x44778f
                    && raw[offset+signature.len()..].starts_with(RECORD_TAIL)
                    && block[24].next_ip32() == 0x44778f + RECORD_TAIL.len() as u32;
                if batch_record { source.push_str("if !m.try_draw_record_batch() {\n"); }
                source.push_str(&format!("if !{kernel} {{\n"));
                for instruction in &block[..count] {
                    let (statement, _) = lower(instruction)?;
                    source.push_str(&format!("m.tick({})?;\n{statement}\n", instruction.ip32()));
                }
                source.push_str("}\n");
                cursor = count;
            }
        }
        while cursor<block.len() {
            let tail = block[cursor].ip32();
            let entity: Option<(usize, &[u8], &str)> = match (function.start, tail) {
                (0x447720, 0x44778f) => Some((13, RECORD_TAIL, "try_record_call_frame")),
                (0x446740, 0x44678d) => Some((4, &[
                    0x89,0x4c,0x24,0x2c,0x8b,0x4e,0x6c,0x89,0x54,0x24,0x30,0x8b,0x6e,0x74
                ], "try_actor_coordinates")),
                (0x4483e0, 0x44841e) => Some((7, &[
                    0x8b,0x8e,0xa4,0,0,0,0x8b,0x96,0xa0,0,0,0,0x51,0x8b,0x8c,0x24,0xa4,0,0,0,
                    0x52,0x51,0x50
                ], "try_scene_child_args")),
                _ => None,
            };
            if let Some((count, signature, method)) = entity {
                let offset = (tail - function.start) as usize;
                if cursor + count <= block.len()
                    && raw.get(offset..offset + signature.len()) == Some(signature)
                    && block[cursor + count - 1].next_ip32() == tail + signature.len() as u32 {
                    source.push_str(&format!("if !m.{method}() {{\n"));
                    for instruction in &block[cursor..cursor + count] {
                        let (statement, _) = lower(instruction)?;
                        source.push_str(&format!("m.tick({})?;\n{statement}\n", instruction.ip32()));
                    }
                    source.push_str("}\n");
                    cursor += count;
                    if batch_record && tail == 0x44778f { source.push_str("}\n"); }
                    continue;
                }
            }
            if function.start == 0x445ed0 && tail == 0x445eda && cursor + 6 <= block.len()
                && raw.get(10..25) == Some(&[0x53,0x55,0x56,0x8b,0x74,0x24,0x24,
                    0x8b,0x5c,0x24,0x14,0x8b,0x6c,0x24,0x10][..]) {
                source.push_str("if !m.try_matrix_args() {\n");
                for i in &block[cursor..cursor+6] {
                    let (statement, _) = lower(i)?;
                    source.push_str(&format!("m.tick({})?;\n{statement}\n", i.ip32()));
                }
                source.push_str("}\n");
                cursor += 6;
                continue;
            }
            let exit = match (function.start,tail) {
                (0x447720,0x447756 | 0x447934) => Some((776u32,true,false)),
                (0x446740,0x446a58) => Some((420,true,false)),
                (0x446740,0x446b0c) => Some((420,false,false)),
                (0x4483e0,0x448783) => Some((136,false,true)),
                _ => None,
            };
            if let Some((locals,zero,swap)) = exit {
                let mut expected = if zero { vec![0x5f,0x5e,0x5d,0x33,0xc0] }
                    else if swap { vec![0x5f,0x5d,0x5e] } else { vec![0x5f,0x5e,0x5d] };
                expected.extend([0x5b,0x81,0xc4]);
                expected.extend(locals.to_le_bytes());
                expected.push(0xc3);
                let last = tail + expected.len() as u32 - 1;
                if block.len()-cursor == (if zero {7} else {6})
                    && block.last().unwrap().ip32() == last
                    && executable_bytes(bytes,u64::from(tail),expected.len())? == expected.as_slice()
                {
                    source.push_str(&format!("if m.try_graphics_return::<{locals},{zero},{swap}>({last}) {{ return Ok(Flow::Return(0)); }}\n"));
                }
            }
            if graphics_routine || matches!(function.start, 0x43af10 | 0x446740 | 0x447720 | 0x4470e0
                | 0x445e10 | 0x4460e0 | 0x446000 | 0x44ace0 | 0x427b00
                | 0x401850 | 0x4448d0 | 0x436390 | 0x43b0a0 | 0x446c20 | 0x4457a0
                | 0x42eff0 | 0x42f070 | 0x4483e0 | 0x445ed0
                | 0x446fe0 | 0x445c20 | 0x436010 | 0x436420 | 0x4362c0) {
                // Two independent MOV loads share a page validation. Never
                // speculate through a store, a dependent address or a branch.
                if graphics_routine && cursor + 1 < block.len() {
                    let a = block[cursor];
                    let b = block[cursor + 1];
                    // Read three object fields together, retaining the original x87 push.
                    // Reuse the computed address for both LEA and its consuming PUSH.
                    // Keep the first register write visible on a partial budget or stack fault.
                    if a.code() == iced_x86::Code::Lea_r32_m
                        && b.code() == iced_x86::Code::Push_r32
                        && a.op0_register() == b.op0_register() && a.op0_register() != Register::ESP
                        && a.segment_prefix() == Register::None
                        && (cursor + 2 == block.len() || block[cursor+2].mnemonic() != Mnemonic::Push)
                    {
                        let reg = register(a.op0_register())?.0;
                        let addr = self::address(a)?;
                        source.push_str(&format!("m.tick({})?; let ptr={addr}; m.regs[{reg}]=ptr;\nm.tick({})?; m.push32(ptr)?;\n", a.ip32(), b.ip32()));
                        cursor += 2;
                        continue;
                    }
                    if function.start == 0x446740 && a.code() == iced_x86::Code::Fild_m32int
                        && cursor + 2 < block.len() {
                        let c = block[cursor + 2];
                        if [b,c].iter().all(|i| i.code() == iced_x86::Code::Mov_r32_rm32
                            && i.op1_kind() == OpKind::Memory && i.memory_base() == a.memory_base())
                            && [a,b,c].iter().all(|i| i.segment_prefix() == Register::None)
                            && b.op0_register() != c.memory_base() && b.op0_register() != c.memory_index() {
                            source.push_str(&format!("if !m.try_fild_pair([{},{},{}],[{},{}],{},{})? {{\n",
                                self::address(a)?, self::address(b)?, self::address(c)?,
                                register(b.op0_register())?.0, register(c.op0_register())?.0, a.ip32(), c.ip32()));
                            for i in [a,b,c] {
                                let (statement, _) = lower(i)?;
                                source.push_str(&format!("m.tick({})?; {statement}\n",i.ip32()));
                            }
                            source.push_str("}\n");
                            cursor += 3;
                            continue;
                        }
                    }
                    // Preserve XOR flags and the cleared destination on a faulting byte load.
                    if matches!(function.start, 0x446000 | 0x4460e0)
                        && a.mnemonic() == Mnemonic::Xor && a.op0_kind() == OpKind::Register
                        && a.op1_kind() == OpKind::Register && a.op0_register() == a.op1_register()
                        && b.code() == iced_x86::Code::Mov_r8_rm8 && b.op1_kind() == OpKind::Memory
                        && b.segment_prefix() == Register::None {
                        let (dst, _, width) = register(a.op0_register())?;
                        if width == 32 && register(b.op0_register())? == (dst,0,8) {
                            source.push_str(&format!("m.tick({})?; m.logic(0,32); m.regs[{dst}]=0; m.tick({})?; m.regs[{dst}]={};\n",
                                a.ip32(), b.ip32(), read(b,1)?));
                            cursor += 2;
                            continue;
                        }
                    }
                    if [a,b].iter().all(|i| i.code() == iced_x86::Code::Mov_rm32_r32
                        && i.op0_kind() == OpKind::Memory && i.segment_prefix() == Register::None)
                        && a.memory_base() == b.memory_base()
                        && a.memory_index() == b.memory_index()
                        && a.memory_index_scale() == b.memory_index_scale()
                        && a.memory_displacement32().wrapping_add(4) == b.memory_displacement32()
                    {
                        let addr = self::address(a)?;
                        let ra = register(a.op1_register())?.0;
                        let rb = register(b.op1_register())?.0;
                        source.push_str(&format!("if !m.try_store_pair({addr},m.regs[{ra}],m.regs[{rb}],{}) {{\n",b.ip32()));
                        for i in [a,b] {
                            let (statement, _) = lower(i)?;
                            source.push_str(&format!("m.tick({})?; {statement}\n",i.ip32()));
                        }
                        source.push_str("}\n");
                        cursor += 2;
                        continue;
                    }
                    if [a,b].iter().all(|i| i.code() == iced_x86::Code::Mov_r32_rm32
                        && i.op1_kind() == OpKind::Memory && i.segment_prefix() == Register::None)
                        // Stack and object fields usually occupy distinct pages.
                        // Leave mismatched bases scalar so the next pair can still fuse.
                        && a.memory_base() == b.memory_base()
                        && a.memory_index() == b.memory_index()
                        && a.memory_index_scale() == b.memory_index_scale()
                        && a.op0_register() != b.memory_base() && a.op0_register() != b.memory_index()
                    {
                        let ra = register(a.op0_register())?.0;
                        let rb = register(b.op0_register())?.0;
                        let x = self::address(a)?;
                        let y = self::address(b)?;
                        // 0043AF10 reads three components in reverse address order.
                        // Materialize all addresses only when earlier loads cannot change them.
                        if let Some(&c) = block.get(cursor + 2) {
                            if c.code() == iced_x86::Code::Mov_r32_rm32
                                && c.op1_kind() == OpKind::Memory
                                && c.segment_prefix() == Register::None
                                && c.memory_base() == a.memory_base()
                                && c.memory_index() == a.memory_index()
                                && c.memory_index_scale() == a.memory_index_scale()
                                && [a, b].iter().all(|i| i.op0_register() != c.memory_base()
                                    && i.op0_register() != c.memory_index())
                            {
                                let rc = register(c.op0_register())?.0;
                                let z = self::address(c)?;
                                source.push_str(&format!(
                                    "if !m.try_graphics_triple([{x},{y},{z}],[{ra},{rb},{rc}],{}) {{\n", c.ip32()));
                                for i in [a, b, c] {
                                    let (statement, _) = lower(i)?;
                                    source.push_str(&format!("m.tick({})?; {statement}\n", i.ip32()));
                                }
                                source.push_str("}\n");
                                cursor += 3;
                                continue;
                            }
                        }
                        source.push_str(&format!("if !m.try_graphics_pair({x},{y},{ra},{rb},{}) {{\n",b.ip32()));
                        for i in [a,b] {
                            let (statement, _) = lower(i)?;
                            source.push_str(&format!("m.tick({})?; {statement}\n",i.ip32()));
                        }
                        source.push_str("}\n");
                        cursor += 2;
                        continue;
                    }
                }
                // Consecutive integer register moves have no observable memory,
                // flags or FPU effects. Preserve dependencies in source order.
                let moves = block[cursor..].iter().take(8).take_while(|i| {
                    i.mnemonic() == Mnemonic::Mov && !i.has_lock_prefix()
                        && (0..2).all(|op| i.op_kind(op) == OpKind::Register
                            && matches!(register(i.op_register(op)), Ok((_, _, 32))))
                }).count();
                if moves >= 2 {
                    let run = &block[cursor..cursor + moves];
                    let last = run[moves - 1].ip32();
                    source.push_str(&format!("if m.budget.saturating_sub(m.steps) >= {moves} {{\n"));
                    let mut written = BTreeSet::new();
                    for i in run {
                        let dst = register(i.op_register(0))?.0;
                        let src = register(i.op_register(1))?.0;
                        let value = if written.contains(&src) {
                            format!("r{src}")
                        } else {
                            format!("m.regs[{src}]")
                        };
                        source.push_str(&format!("let r{dst} = {value};\n"));
                        written.insert(dst);
                    }
                    for dst in written {
                        source.push_str(&format!("m.regs[{dst}] = r{dst};\n"));
                    }
                    source.push_str(&format!("m.steps += {moves}; m.pc = {last};\n}} else {{\n"));
                    for i in run {
                        let (statement, _) = lower(i)?;
                        source.push_str(&format!("m.tick({})?; {statement}\n", i.ip32()));
                    }
                    source.push_str("}\n");
                    cursor += moves;
                    continue;
                }
                let pops = block[cursor..].iter().take(8).take_while(|i| {
                    i.code() == iced_x86::Code::Pop_r32
                        && matches!(register(i.op0_register()), Ok((idx, _, 32)) if idx != 4)
                }).count();
                if graphics_routine && pops >= 2 {
                    let args = &block[cursor..cursor + pops];
                    let regs: Vec<_> = args.iter().map(|i| register(i.op0_register()).unwrap().0).collect();
                    let last = args[pops-1].ip32();
                    source.push_str(&format!("if !m.try_pop_regs({regs:?},{last}) {{\n"));
                    for i in args {
                        let (statement, _) = lower(i)?;
                        source.push_str(&format!("m.tick({})?;\n{statement}\n",i.ip32()));
                    }
                    source.push_str("}\n");
                    cursor += pops;
                    continue;
                }
                let pushes = block[cursor..].iter().take(8).take_while(|i| {
                    i.mnemonic() == Mnemonic::Push && match i.op_kind(0) {
                        OpKind::Immediate32 | OpKind::Immediate8to32 => true,
                        OpKind::Register => matches!(register(i.op_register(0)), Ok((r, _, 32)) if r != 4),
                        _ => false,
                    }
                }).count();
                if pushes >= 2 {
                    let args = &block[cursor..cursor+pushes];
                    let values = args.iter().map(|i| read(i,0)).collect::<Result<Vec<_>>>()?.join(",");
                    let last = args[pushes-1].ip32();
                    source.push_str(&format!("if !m.try_push_args([{values}],{last}) {{\n"));
                    for i in args {
                        let (statement, _) = lower(i)?;
                        source.push_str(&format!("m.tick({})?;\n{statement}\n",i.ip32()));
                    }
                    source.push_str("}\n");
                    cursor += pushes;
                    continue;
                }
            }
            if translated && cursor == 40 { source.push_str("Ok(())\n}\nscalar_axes(m)?;\n}\n"); }
            if paired_source && cursor == 20 { source.push_str("}\n"); }
            if rotation && cursor == 35 { source.push_str("}\n"); }
            if scratch_affine && cursor == 84 {
                source.push_str("}\n");
                if block.len() == 103 && sha256(executable_bytes(bytes, 0x410532, 0x51)?)
                    == "89b8587fb7ae119d1b7aaeb1bc48c533c3c28da3d2410eea5ec5b3715fa9f8b6" {
                    source.push_str("if m.try_affine_copy_return() { return Ok(Flow::Return(0)); }\n");
                }
            }
            if function.start==0x40f7a0&&matches!(block[cursor].ip32(),0x40f866|0x40f889){
                let horizontal=block[cursor].ip32()==0x40f866;
                let(count,end,expected,translation,coordinate,reload)=if horizontal{(10,0x40f889,"f1374442b835d5b4a256a1ce316d52b4b6b27664c2311ed1d16621394e49327f",48,32,"Some(10695488)")}else{(9,0x40f8a7,"6278ea325ec5294577407d2cda3fab7d4f6b64ea83180fd15789292e30bf01db",52,28,"None")};
                if block.len()-cursor<count||block[cursor+count-1].next_ip32()!=end||sha256(executable_bytes(bytes,u64::from(block[cursor].ip32()),(end-block[cursor].ip32())as usize)?)!=expected{return Err("Reviewed projection offset prefix changed".into());}
                if paired_offsets && horizontal {
                    source.push_str("if !m.try_project_offsets32(8429228,10670164,10695488)? {\n");
                }
                let pcs=block[cursor..cursor+count].iter().map(|i|i.ip32().to_string()).collect::<Vec<_>>().join(",");
                source.push_str(&format!("// Ordered projection offset: checked80-bit kernel, exact source fallback.\nif !m.try_project_offset32(&[{pcs}],8429228,m.regs[0].wrapping_add({translation}),m.regs[0].wrapping_add(56),10670164,m.regs[1].wrapping_sub({coordinate}),{reload})? {{\n"));
                for i in &block[cursor..cursor+count]{source.push_str(&format!("// Guest {:08x}: {:?}\nm.tick({})?;\n",i.ip32(),i.code(),i.ip32()));let(statement,end)=lower(i)?;assert!(!end);source.push_str(&statement);source.push('\n');}
                source.push_str("}\n");
                if paired_offsets && !horizontal { source.push_str("}\n"); }
                cursor+=count;continue;
            }
            if function.start==0x40f7a0&&matches!(block[cursor].ip32(),0x40f825|0x40f845){
                let horizontal=block[cursor].ip32()==0x40f825;
                let(count,end,expected,origin,coordinate,reload)=if horizontal{(11,0x40f845,"4c951d589d8457d2a932c1718b43c07d5b26e26f2012aa85c97566835d714e0e",8429228,"m.regs[1]","None")}else{(9,0x40f864,"9c4aa9c579302beff6960539496eacbb2f9d2ea73faf1dbe4ecf43c4b93d164c",8429224,"m.regs[1].wrapping_sub(28)","Some(10695488)")};
                if block.len()-cursor<count||block[cursor+count-1].next_ip32()!=end||sha256(executable_bytes(bytes,u64::from(block[cursor].ip32()),(end-block[cursor].ip32())as usize)?)!=expected{return Err("Reviewed perspective axis prefix changed".into());}
                let pcs=block[cursor..cursor+count].iter().map(|i|format!("{}",i.ip32())).collect::<Vec<_>>().join(",");
                source.push_str(&format!("// Ordered perspective axis: checked80-bit kernel, exact scalar fallback.\nif !m.try_project_axis32(&[{pcs}],{origin},{coordinate},10670164,{reload},{horizontal})? {{\n"));
                for i in &block[cursor..cursor+count]{source.push_str(&format!("// Guest {:08x}: {:?}\nm.tick({})?;\n",i.ip32(),i.code(),i.ip32()));let(statement,end)=lower(i)?;assert!(!end);source.push_str(&statement);source.push('\n');}
                source.push_str("}\n");
                if paired_axes && !horizontal { source.push_str("}\n"); }
                cursor+=count;continue;
            }
            if let Some((count,call))=dot_expression(&block[cursor..])?{
                source.push_str(&format!("// Ordered floating expression: checked native kernel, exact scalar fallback.\nif !{call} {{\n"));
                for i in &block[cursor..cursor+count]{
                    source.push_str(&format!("// Guest {:08x}: {:?}\nm.tick({})?;\n",i.ip32(),i.code(),i.ip32()));
                    let(statement,end)=lower(i)?;assert!(!end);source.push_str(&statement);source.push('\n');
                }
                source.push_str("}\n");cursor+=count;continue;
            }
            if graphics_routine && !matches!(function.start, 0x464c70 | 0x40f7a0) {
                let consumed = register_run(&mut source, &block[cursor..])?;
                if consumed != 0 {
                    cursor += consumed;
                    continue;
                }
            }
            let i=block[cursor];cursor+=1;
            source.push_str(&format!(
                "// Guest {:08x}: {:?}\nm.tick({})?;\n",
                i.ip32(),
                i.code(),
                i.ip32()
            ));
            if matches!(i.ip32(),0x410d80|0x464c70|0x464e64|0x4659b2|0x42f03e){
                // Fail rather than apply the base-only visual annotation to a changed instruction.
                let expected:&[u8]=match i.ip32(){0x410d80=>&[0x8b,0x44,0x24,0x04],0x464c70=>&[0x81,0xec,0xe4,0,0,0],0x464e64=>&[0x8b,0x84,0xbc,0xc0,0,0,0],0x42f03e=>&[0xc3],_=>&[0x8b,0x6c,0x24,0x38]};
                if executable_bytes(bytes,i.ip(),expected.len())?!=expected{return Err("Reviewed visual HUD instruction changed".into());}
                // Host-only metadata for complete HUD command groups, not guest bytes.
                source.push_str(&format!("m.visual_event({})?;\n",i.ip32()));
            }
            if settings_contract.is_some() && matches!(i.ip32(),
                0x40ec1b | 0x46ba09 | 0x46ba89 | 0x46ba8e | 0x46bd29 | 0x46bd4a |
                0x46becb | 0x46bf47 | 0x46c046 | 0x46c0a5 | 0x46c175
            ) {
                source.push_str(&format!(
                    "if let Some(target) = m.title_settings_hook({})? {{ return Ok(Flow::Jump(target)); }}\n",
                    i.ip32()
                ));
            }
            if i.ip32() == 0x43bd8d {
                if i.mnemonic() != Mnemonic::Call || i.near_branch32() != 0x43bc70
                    || executable_bytes(bytes, 0x43bd83, 10)? != [0x6a,4,0x6a,6,0x6a,4,0x50,0x57,0x6a,0]
                {
                    return Err("Reviewed player bubble arguments changed".into());
                }
                source.push_str("m.localize_player_bubble()?;\n");
            }
            if i.ip32() == 0x439e39 {
                if i.mnemonic() != Mnemonic::Call || i.near_branch32() != 0x4370d0
                    || executable_bytes(bytes, 0x439e3e, 5)? != [0xe8, 0x9d, 0xf6, 0xff, 0xff]
                    || sha256(executable_bytes(bytes, 0x4370d0, 0x17d)?) != "a70f945d0e53d638af98f4a0005e84890c0dc045a6a3620cfd94ca6a811733b0"
                {
                    return Err("Reviewed source input poll changed".into());
                }
                source.push_str("if m.source_input_poll()? { return Ok(Flow::Jump(0x439e3e)); }\n");
            }
            if i.ip32() == 0x43253a {
                // Only the reviewed wrapper and scene timer call sites have this stack contract.
                if sha256(executable_bytes(bytes, 0x432520, 30)?) != "a8d19632bc62bcbc0d79ff644fd31999062d7b9e437a99da75a3f3e58c924926"
                    || sha256(executable_bytes(bytes, 0x4394f5, 0x56c)?) != "e5c77258e146734b05605ece438bc7b7aefdaf113c6d44982b45cb2a676554f2" {
                    return Err("Reviewed gameplay timer sites changed".into());
                }
                source.push_str("m.gameplay_timer_gate()?;\n");
            }
            if matches!(i.ip32(),0x43952e|0x4395f3|0x439756|0x4397f2|0x439892|0x439920|0x43999a|0x439a24){
                // Count only the existing gated logic call in each supported scene.
                let(target,scene,branch)=match i.ip32(){0x43952e=>(0x436010,0,0x4394f5u32),0x4395f3=>(0x46c200,2,0x4395be),0x439756=>(0x452010,10,0x439721),0x4397f2=>(0x408c70,4,0x4397be),0x439920=>(0x43b1b0,7,0x4398eb),0x43999a=>(0x44d0f0,3,0x439965),0x439a24=>(0x4218b0,11,0x4399f3),_=>(0x45d5b0,6,0x43985e)};
                if executable_bytes(bytes,0x439a90+scene*4,4)?!=branch.to_le_bytes(){return Err("Reviewed scene dispatch table changed".into());}
                if i.mnemonic()!=Mnemonic::Call||i.near_branch32()!=target{return Err("Reviewed scene update call changed".into());}
                source.push_str("// Host-only observation of the original gated scene update.\nm.record_logic_update();\n");
            }

            if i.mnemonic() == Mnemonic::Call && i.near_branch32() == 0x47010c && entries.contains(&0x47010c) {
                if sha256(executable_bytes(bytes,0x47010c,0x27)?) != "d0a2aca68648a0ae9d5cbfae1b276d4a64d4f797fc0c60f28b64096cdfa3148c" {
                    return Err("Reviewed direct conversion call target changed".into());
                }
                let next = i.next_ip32();
                source.push_str(&format!("if m.try_truncate_call({next}) {{ return Ok(Flow::Jump({next})); }}\n"));
            }
            let (statement, end) = lower(i)?;
            // The previous iteration stored EDX in the head slot, then read
            // the next link into ESI. No write occurs before the back edge.
            // Cold entry and resumed slices still perform both original reads.
            if forward_node && matches!(i.ip32(), 0x43beae | 0x43beb1) {
                source.push_str("if !linked_backedge {\n");
                source.push_str(&statement);
                if i.ip32() == 0x43beb1 {
                    source.push_str("\n} else { m.regs[2] = m.regs[6]; }\n");
                } else {
                    source.push_str("\n}\n");
                }
            } else {
                source.push_str(&statement);
            }
            source.push('\n');
            if i.ip32() == 0x405ac7 {
                if executable_bytes(bytes, i.ip(), 4)? != [0x3b, 0xc1, 0x74, 0x0b] {
                    return Err("Reviewed character slot conflict comparison changed".into());
                }
                source.push_str("m.resolve_character_slot_conflict();\n");
            }
            if i.ip32() == 0x405c2e {
                if executable_bytes(bytes, i.ip(), 4)? != [0x39, 0x1e, 0x75, 0x0e] {
                    return Err("Reviewed cross-player character refresh comparison changed".into());
                }
                source.push_str("m.resolve_character_slot_conflict();\n");
            }
            if i.ip32() == 0x430814 {
                if executable_bytes(bytes, i.ip(), 7)? != [0x89, 0x04, 0x95, 0x34, 0x31, 0x48, 0]
                    || i.next_ip32() != 0x43081b
                {
                    return Err("Reviewed best time store changed".into());
                }
                source.push_str(
                    "m.push32(m.flags)?; m.push32(m.regs[0])?; m.push32(m.regs[1])?; m.push32(m.regs[2])?;\n\
                     return Ok(Flow::Call { target: 0x4306a0, return_to: 0x430838 });\n",
                );
                terminated = true;
                break;
            }
            if matches!(i.ip32(),0x45e02c|0x45e031|0x45e1b2){
                let expected:&[u8]=if i.ip32()==0x45e031{&[0x83,0xcf,0xff]}else{&[0xb8,0x80,0x02,0,0]};
                if executable_bytes(bytes,i.ip(),expected.len())?!=expected{return Err("Reviewed StageSelect visual tile iterator changed".into());}
                let reg=if i.ip32()==0x45e031{7}else{0};
                source.push_str(&format!("// Native background coverage only; preserve source flags.\nm.regs[{reg}]=m.visual_constant({},m.regs[{reg}]);\n",i.ip32()));
            }
            terminated = end;
            if end {
                break;
            }
        }
        // Check the budget once on straight-line paths. A partial slice must
        // still stop at the exact instruction, even when a memory read faults.
        if graphics_routine && block.len() >= 3 {
            let body = &source[scalar_start..];
            if !body.contains("fn ") && !body.contains("m.steps")
                && !body.contains("try_fob_opcode") && !body.contains("try_entity_link_walk")
                && body.matches("m.tick(").count() == block.len()
                && !body.contains("loop {") && !body.contains("while ")
            {
                let guarded = body.replace("m.tick(", "m.graphics_tick(block_fits,");
                source.truncate(scalar_start);
                source.push_str(&format!("let block_fits=m.budget.saturating_sub(m.steps)>={};\n",block.len()));
                source.push_str(&guarded);
            }
        }
        if !terminated {
            source.push_str(&format!(
                "Ok(Flow::Jump({}))\n",
                block.last().unwrap().next_ip32()
            ));
        }
        if !links.is_empty() {
            source.push_str("}\n");
            // A vertex returns from the axis block to depth for the next
            // vertex. Consume that jump in this loop without growing the stack.
            let vertices = *address == 0x40f7b5;
            let scan = vertices || links.contains(address);
            if forward_node { source.push_str("let mut linked_backedge = false;\n"); }
            if scan { source.push_str("loop {\n"); }
            if !reviewed.is_empty() && !terminated && block.len() == 1
                && matches!(*address, 0x428ada..=0x428b38 | 0x428d2c | 0x427b60..=0x427b78)
                && links == [block.last().unwrap().next_ip32()]
                && blocks.contains_key(&links[0]) {
                let next = links[0];
                source.push_str(&format!("let flow=step(m)?;\nif m.link_block({next}) {{ return b_{next:08x}(m); }}\nOk(flow)\n}}\n"));
                continue;
            }
            if forward_node {
                source.push_str("let flow=step(m, linked_backedge)?;\nmatch flow {\n");
            } else {
                source.push_str("let flow=step(m)?;\nmatch flow {\n");
            }
            for &next in links {
                if !blocks.contains_key(&next) { continue; }
                source.push_str(&format!("Flow::Jump({next}) if m.link_block({next}) => "));
                if next == *address {
                    if forward_node {
                        source.push_str("{ linked_backedge = true; continue; },\n");
                    } else {
                        source.push_str("continue,\n");
                    }
                } else if vertices {
                    source.push_str(&format!("match b_{next:08x}(m)? {{ Flow::Jump({address}) if m.link_block({address}) => continue, other => return Ok(other) }},\n"));
                } else {
                    source.push_str(&format!("return b_{next:08x}(m),\n"));
                }
            }
            source.push_str("_ => return Ok(flow),\n}\n");
            if scan { source.push_str("}\n"); }
        }
        source.push_str("}\n");
    }
    let mut routes: Vec<_> = blocks.keys().copied().collect();
    if function.start == 0x430740 {
        // Use verified padding as the return address of the injected call.
        if executable_bytes(bytes, 0x430838, 8)? != [0x90; 8] {
            return Err("Best Times continuation address is no longer padding".into());
        }
        source.push_str(
            "pub fn b_00430838(m: &mut Machine) -> Result<Flow> {
             m.regs[2] = m.pop32()?;
             m.regs[1] = m.pop32()?;
             m.regs[0] = m.pop32()?;
             m.flags = m.pop32()?;
             Ok(Flow::Jump(0x43081b))
             }
",
        );
        routes.push(0x430838);
    }
    Ok((source, routes))
}

#[cfg(test)]
#[test]
#[ignore = "requires RBO_TEST_AREA_RECORD_EXE pointing to the user's base game executable"]
fn generate_render_optimization_hooks() {
    let path = std::env::var_os("RBO_TEST_AREA_RECORD_EXE").expect("Set RBO_TEST_AREA_RECORD_EXE");
    let bytes = std::fs::read(path).unwrap();
    for (start, end, hook) in [(0x4461d0, 0x4462ea, "try_sort_render_records"), (0x4461d0, 0x4462ea, "try_collect_render_records"), (0x449080, 0x4490b9, "try_render_reciprocal_depth")] {
        let function = Function { start, end, group: "test", name: "render" };
        let (source, _) = generate_function(&bytes, &function, &BTreeSet::from([start])).unwrap();
        assert!(source.contains(hook));
    }
}

#[cfg(test)]
#[test]
#[ignore = "requires RBO_TEST_AREA_RECORD_EXE pointing to the user's base game executable"]
fn generate_area_record_save_call() {
    let path = std::env::var_os("RBO_TEST_AREA_RECORD_EXE").expect("Set RBO_TEST_AREA_RECORD_EXE");
    let bytes = std::fs::read(path).unwrap();
    let functions = START_SCRIPT_ADDITIONS;
    let entries = functions.iter().map(|f| f.start).collect();
    let writer = functions.iter().find(|f| f.start == 0x4306a0).unwrap();
    let update = functions.iter().find(|f| f.start == 0x430740).unwrap();
    let (_, writer_routes) = generate_function(&bytes, writer, &entries).unwrap();
    assert!(writer_routes.contains(&0x4306a0));
    let (source, update_routes) = generate_function(&bytes, update, &entries).unwrap();
    assert!(update_routes.contains(&0x43081b));
    assert!(update_routes.contains(&0x430838));
    assert!(source.contains("target: 0x4306a0, return_to: 0x430838"));
}

fn image_parts(bytes: &[u8]) -> Result<(ImageManifest, Vec<(String, Vec<u8>)>)> {
    let pe = PeFile32::parse(bytes)?;
    let base = pe.nt_headers().optional_header.image_base.get(LE);
    let size = pe.nt_headers().optional_header.size_of_image.get(LE);
    let headers = pe.nt_headers().optional_header.size_of_headers.get(LE);
    let mut imports = vec![];
    if let Some(table) = pe.import_table()? {
        let mut descriptors = table.descriptors()?;
        while let Some(d) = descriptors.next()? {
            let library = String::from_utf8(table.name(d.name.get(LE))?.to_vec())?;
            let original = d.original_first_thunk.get(LE);
            let mut thunks = table.thunks(if original != 0 {
                original
            } else {
                d.first_thunk.get(LE)
            })?;
            let mut index = 0;
            while let Some(t) = thunks.next::<object::pe::ImageNtHeaders32>()? {
                let (name, ordinal) = match table.import::<object::pe::ImageNtHeaders32>(t)? {
                    PeImport::Name(_, n) => (Some(String::from_utf8(n.to_vec())?), None),
                    PeImport::Ordinal(n) => (None, Some(n)),
                };
                imports.push(Import {
                    stub: 0x20000000 + imports.len() as u32 * 16,
                    slot: base + d.first_thunk.get(LE) + index * 4,
                    library: library.clone(),
                    name,
                    ordinal,
                });
                index += 1;
            }
        }
    }
    let mut chunks = vec![(
        "headers.bin".into(),
        bytes
            .get(..headers as usize)
            .ok_or("Truncated headers")?
            .to_vec(),
    )];
    let mut segments = vec![Segment {
        base,
        size: headers,
        permission: Permission::ReadOnly,
        name: "PE headers (inert)".into(),
        file: "headers.bin".into(),
        sha256: sha256(&chunks[0].1),
    }];
    for (index, section) in pe.sections().enumerate() {
        let mut data = section.data()?.to_vec();
        let start = section.address() as u32;
        for import in &imports {
            if import.slot >= start && (import.slot - start) as usize + 4 <= data.len() {
                let o = (import.slot - start) as usize;
                data[o..o + 4].copy_from_slice(&import.stub.to_le_bytes());
            }
        }
        let length = (section.size().max(data.len() as u64) + 0xFFF) & !0xFFF;
        let writable = matches!(section.flags(),object::SectionFlags::Coff{characteristics} if characteristics&object::pe::IMAGE_SCN_MEM_WRITE!=0);
        let file = format!("section-{index}.bin");
        let hash = sha256(&data);
        segments.push(Segment {
            base: start,
            size: length.try_into()?,
            permission: if writable {
                Permission::ReadWrite
            } else {
                Permission::ReadOnly
            },
            name: format!("{} (inert guest data)", section.name()?),
            file: file.clone(),
            sha256: hash,
        });
        chunks.push((file, data));
    }
    Ok((
        ImageManifest {
            schema_version: 1,
            source_sha256: BASE_SHA256.into(),
            image_base: base,
            image_size: size,
            segments,
            icons: crate::resources::source_icons(bytes)?,
            imports,
        },
        chunks,
    ))
}

pub fn prepare_init(source: &Path, destination: &Path) -> Result<PathBuf> {
    prepare_profile(source, destination, InitProfile::Application)
}
pub fn prepare_profile(source: &Path, destination: &Path, profile: InitProfile) -> Result<PathBuf> {
    let bytes = read_exe(source)?;
    if sha256(&bytes) != BASE_SHA256 {
        return Err("Initialization build requires the identified base SHA-256".into());
    }
    let destination = validate_destination(source, destination)?;
    let (mut image, chunks) = image_parts(&bytes)?;
    if matches!(
        profile,
        InitProfile::CalendarSeed
            | InitProfile::PreEngine
            | InitProfile::EnginePrefix
            | InitProfile::EngineSystem
            | InitProfile::EngineConfig
            | InitProfile::VisualPrefix
            | InitProfile::ImageDecode
            | InitProfile::TextureUpload
            | InitProfile::UvVertices
            | InitProfile::UvDraw
            | InitProfile::UvCalibration
            | InitProfile::UvReadback
            | InitProfile::GameTables
            | InitProfile::FontTables
            | InitProfile::AudioBootstrap
            | InitProfile::AreaRecords
            | InitProfile::SceneTables
            | InitProfile::SystemMessages
            | InitProfile::PreScene
            | InitProfile::IntroInit
            | InitProfile::IntroFrame | InitProfile::TitleFrame
    ) {
        // Explicit CRT boundary replacement, not an original DLL import.
        image.imports.push(Import {
            stub: 0x478e66,
            slot: 0,
            library: "RBOCRT".into(),
            name: Some("EnvironmentLookup".into()),
            ordinal: None,
        });
    }
    if matches!(
        profile,
        InitProfile::EngineConfig
            | InitProfile::VisualPrefix
            | InitProfile::ImageDecode
            | InitProfile::TextureUpload
            | InitProfile::UvVertices
            | InitProfile::UvDraw
            | InitProfile::UvCalibration
            | InitProfile::UvReadback
            | InitProfile::GameTables
            | InitProfile::FontTables
            | InitProfile::AudioBootstrap
            | InitProfile::AreaRecords
            | InitProfile::SceneTables
            | InitProfile::SystemMessages
            | InitProfile::PreScene
            | InitProfile::IntroInit
            | InitProfile::IntroFrame | InitProfile::TitleFrame
            | InitProfile::InputCallback
    ) {
        image.imports.extend(rbo_runtime::com32::imports());
        image.imports.extend(rbo_runtime::com32::d3d_imports());
        image
            .imports
            .extend(rbo_runtime::com32::d3d_device_imports());
        image.imports.extend(rbo_runtime::com32::surface_imports());
        image.imports.extend(rbo_runtime::com32::clipper_imports());
        image.imports.extend(rbo_runtime::com32::input_imports());
        image.imports.extend(rbo_runtime::com32::device_imports());
        image.imports.extend(rbo_runtime::com32::sound_imports());
        image.imports.extend(
            rbo_runtime::com32::sound_buffer_imports()
                .into_iter()
                .chain(rbo_runtime::com32::sound_notify_imports()),
        );
    }
    if matches!(
        profile,
        InitProfile::EngineConfig
            | InitProfile::VisualPrefix
            | InitProfile::ImageDecode
            | InitProfile::TextureUpload
            | InitProfile::UvVertices
            | InitProfile::UvDraw
            | InitProfile::UvCalibration
            | InitProfile::UvReadback
            | InitProfile::GameTables
            | InitProfile::FontTables
            | InitProfile::AudioBootstrap
            | InitProfile::AreaRecords
            | InitProfile::SceneTables
            | InitProfile::SystemMessages
            | InitProfile::PreScene
            | InitProfile::IntroInit
            | InitProfile::IntroFrame | InitProfile::TitleFrame
    ) {
        image.imports.push(Import {
            stub: 0x46fed7,
            slot: 0,
            library: "RBOCRT".into(),
            name: Some("FormatTitleBackground".into()),
            ordinal: None,
        });
        image.imports.push(Import {
            stub: 0x4245f0,
            slot: 0,
            library: "RBOAPP".into(),
            name: Some("SkipLegacyNotice".into()),
            ordinal: None,
        });
    }
    if matches!(profile, InitProfile::TitleFrame) {
        for (stub, name) in [(0x44c5b0, "Start"), (0x44c8b0, "Poll"), (0x44c5f0, "Stop")] {
            image.imports.push(Import { stub, slot: 0, library: "RBOMOVIE".into(), name: Some(name.into()), ordinal: None });
        }
    }
    let mut modules = vec![];
    let mut dispatch = String::from("use rbo_runtime::{Machine,Flow,Result};\n");
    let mut routes = Vec::new();
    let mut compiled_blocks = vec![];
    let mut unique_blocks = std::collections::BTreeSet::new();
    let mut selected_functions = profile.functions().to_vec();
    if matches!(profile, InitProfile::TitleFrame) {
        selected_functions.extend_from_slice(START_SCENE_ADDITIONS);
        selected_functions.extend_from_slice(START_SCRIPT_ADDITIONS);
    }
    let entries = selected_functions.iter().map(|f| f.start)
        .chain(image.imports.iter().map(|import| import.stub)).collect();
    let mut generation_errors = Vec::new();
    for (index, function) in selected_functions.iter().enumerate() {
        let (generated, blocks) = match generate_function(&bytes, function, &entries) {
            Ok(result) => result,
            Err(error) => {
                generation_errors.push(format!("{:08x}: {error}", function.start));
                continue;
            }
        };
        let file = format!(
            "groups/{}/{}_{:08x}.rs",
            function.group, function.name, function.start
        );
        dispatch.push_str(&format!("#[path=\"{file}\"] mod group_{index};\n"));
        for block in blocks {
            if !unique_blocks.insert(block) {
                return Err(format!(
                    "Duplicate generated block {block:08x}; selected function intervals overlap"
                )
                .into());
            }
            routes.push((block, index));
            compiled_blocks.push(block);
        }
        modules.push((file, generated));
    }
    if !generation_errors.is_empty() {
        return Err(format!("Selected source intervals failed generation ({}):\n{}",
            generation_errors.len(), generation_errors.join("\n")).into());
    }
    let stop = profile.stop();
    if !compiled_blocks.contains(&stop)
        && !profile.functions().iter().any(|f| f.end == stop)
        && stop != rbo_runtime::machine::CALLBACK_RETURN
        && stop != 0xfffffffe
    {
        return Err("Selected stop is not a generated control-flow boundary".into());
    }
    if selected_functions.iter().any(|f| f.start == 0x447720)
        && sha256(executable_bytes(&bytes, 0x447720, 0x5e8)?)
            != "e2ff325aa02965c3acbf09fc004e4cfca91cb10e4e17b61cbae39d9de33d53c2" {
        return Err("Reviewed draw routine 00447720 changed".into());
    }
    block_dispatch::emit(&mut dispatch, &routes, &selected_functions);
    // Keep profiling metadata outside the dispatch hot path. Each PC belongs
    // to exactly one generated module, including split and synthetic entries.
    routes.sort_unstable_by_key(|route| route.0);
    dispatch.push_str("pub static OWNERS: &[(u32,u32)] = &[\n");
    for (pc, index) in routes {
        dispatch.push_str(&format!("({pc},{}),\n", selected_functions[index].start));
    }
    dispatch.push_str("];\n");
    // Packaged generator lives beside the kit lockfile on the user's PC.
    let generator = std::env::current_exe()?;
    let compiler_dir = if generator.file_name().and_then(|n| n.to_str()) == Some("generator.exe") {
        generator.with_file_name("crates").join("rbo-recomp")
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
    };
    let runtime = compiler_dir
        .join("../rbo-runtime")
        .canonicalize()?;
    let portable_runtime = runtime
        .to_string_lossy()
        .trim_start_matches("\\\\?\\")
        .replace('\\', "/");
    let host = compiler_dir
        .join("../rbo-host-win32")
        .canonicalize()?;
    let portable_host = host
        .to_string_lossy()
        .trim_start_matches("\\\\?\\")
        .replace('\\', "/");
    let cargo=format!("[package]\nname=\"rbo-bounded-init\"\nversion=\"0.0.0\"\nedition=\"2021\"\n[workspace]\n[dependencies]\nrbo-runtime={{path={portable_runtime:?}}}\nrbo-host-win32={{path={portable_host:?}}}\nserde_json=\"=1.0.145\"\n");
    // All validation/generation precede the first filesystem mutation.
    std::fs::create_dir(&destination)?;
    std::fs::create_dir(destination.join("src"))?;
    std::fs::create_dir(destination.join("src/groups"))?;
    std::fs::create_dir(destination.join("image"))?;
    for (file, data) in chunks {
        std::fs::write(destination.join("image").join(file), data)?;
    }
    for (file, data) in modules {
        let path = destination.join("src").join(file);
        std::fs::create_dir_all(path.parent().ok_or("Missing group directory")?)?;
        std::fs::write(path, data)?;
    }
    std::fs::write(destination.join("src/generated.rs"), dispatch)?;
    std::fs::write(
        destination.join("src/main.rs"),
        if matches!(profile, InitProfile::AudioThread) {
            include_str!("audio_thread_runner.rs.txt")
        } else if matches!(profile, InitProfile::ResourceRead) {
            include_str!("resource_read_runner.rs.txt")
        } else if matches!(profile, InitProfile::ResourceLookup) {
            include_str!("resource_lookup_runner.rs.txt")
        } else if matches!(profile, InitProfile::InputCallback) {
            include_str!("input_callback_runner.rs.txt")
        } else if matches!(profile, InitProfile::ConditionFragments) {
            include_str!("condition_runner.rs.txt")
        } else if matches!(profile, InitProfile::DeviceArrays) {
            include_str!("device_array_runner.rs.txt")
        } else if matches!(profile, InitProfile::WindowProcedure) {
            include_str!("window_runner.rs.txt")
        } else if matches!(profile, InitProfile::TimerGates) {
            include_str!("timer_runner.rs.txt")
        } else if matches!(profile, InitProfile::CalendarSeed) {
            include_str!("seed_runner.rs.txt")
        } else if matches!(profile, InitProfile::SystemData) {
            include_str!("system_runner.rs.txt")
        } else {
            include_str!("init_runner.rs.txt")
        },
    )?;
    std::fs::write(destination.join("Cargo.toml"), cargo)?;
    std::fs::copy(
        compiler_dir.join("../../Cargo.lock"),
        destination.join("Cargo.lock"),
    )?;
    std::fs::write(
        destination.join("image/image-manifest.json"),
        serde_json::to_vec_pretty(&image)?,
    )?;
    std::fs::write(
        destination.join("build-manifest.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "schema_version":1,"source_sha256":BASE_SHA256,"profile":profile.name(),"entry":profile.entry(),"stop_before":profile.stop(),
            "compatibility_adjustments":if matches!(profile,InitProfile::EngineConfig | InitProfile::VisualPrefix | InitProfile::ImageDecode | InitProfile::TextureUpload | InitProfile::UvVertices | InitProfile::UvDraw | InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){serde_json::json!([{"id":"FOB_CONTEXT_DESTROYED","site":0x428d2cu32,"approved_on":"2026-11-22","policy":"Stop destroyed FOB context; retain return values and memory protections; intentional source deviation"},{"id":"SKIP_LEGACY_UPDATE_NOTICE","site":0x4245f0u32,"approved_in":"ADR-0002","policy":"Own cdecl boundary returns acceptance without invoking original update dialog"}])}else{serde_json::json!([])},
            "opening_platform_boundary":if matches!(profile,InitProfile::TitleFrame){serde_json::json!({"start":0x44c5b0u32,"poll":0x44c8b0u32,"stop":0x44c5f0u32,"implementation":"Own Windows MCI MPEG backend; system audio/video clock, speed1000, source scene/skip transitions translated","original_com_implementation_translated":false,"visual_audio_validation":"user pending"})}else{serde_json::Value::Null},
            "probe_wall_clock_limit_seconds":if matches!(profile,InitProfile::TitleFrame){Some(180u32)}else{None},
            "probe_instruction_budget":if matches!(profile,InitProfile::TitleFrame){4000000000u64}else if matches!(profile,InitProfile::IntroInit | InitProfile::IntroFrame){128000000u64}else if matches!(profile,InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){32000000u64}else if matches!(profile,InitProfile::EngineConfig | InitProfile::VisualPrefix | InitProfile::ImageDecode | InitProfile::TextureUpload | InitProfile::UvVertices | InitProfile::UvDraw | InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){8000000u64}else{2000000u64},
            "platform_adapters":[{"id":"D3D7_ENUMERATION_ON_D3D9","trigger":"Native DirectDraw7 QueryInterface(IID_IDirect3D7) returns E_NOINTERFACE","scope":"Bounded D3D9 HAL facade: checked formats, device/depth, texture upload/readback, reviewed quads/states and full windowed presentation; each profile selects its own calls, not general renderer compatibility","decision":"ADR-0005"}],
            "compiled_blocks":compiled_blocks,"tool_version":env!("CARGO_PKG_VERSION"),"game_started":false,
            "constraints":["Bounded profile only; not PE CRT startup or game title","ASCII command line only","Successful bounded operator-new service at 0x0046FE13","Profile-specific stop_before boundary","No untranslated machine-code fallback","Creation pointer messages are opaque forwarding only; dereference fails"],
            "diagnostic_preview":if matches!(profile,InitProfile::IntroFrame | InitProfile::TitleFrame){serde_json::json!({"render_size":[640,480],"client_sizes":[[640,480],[1024,768]],"scope":"Frozen viewer resize after source fade; source VM/render geometry unchanged"})}else{serde_json::Value::Null},
            "title_format_boundary":if matches!(profile,InitProfile::EngineConfig | InitProfile::VisualPrefix | InitProfile::ImageDecode | InitProfile::TextureUpload | InitProfile::UvVertices | InitProfile::UvDraw | InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){serde_json::json!({"address":0x46fed7u32,"contract":"Own cdecl sprintf subset: exact title_bg%03d path indices1..100 and Boot/caution%02d.Img indices1..2; other formats fail"})}else{serde_json::Value::Null},
            "crt_boundaries":if matches!(profile,InitProfile::CalendarSeed|InitProfile::PreEngine|InitProfile::EnginePrefix|InitProfile::EngineSystem|InitProfile::EngineConfig | InitProfile::VisualPrefix | InitProfile::ImageDecode | InitProfile::TextureUpload | InitProfile::UvVertices | InitProfile::UvDraw | InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){serde_json::json!([{ "address":0x478e66u32,"contract":"Observed CRT environment lookup, absent TZ only; present/other variables fail","kind":"Own typed boundary replacement, not original DLL import"}])}else{serde_json::json!([])},
            "builtin_targets":[{"address":0x46FE25u32,"role":"Own success-only size/handler-policy allocation, cdecl","not_implemented":"CRT allocation failures and new-handler calls; policy outside 0/1 rejects"},{"address":0x46FE13u32,"role":"Successful guest heap operator-new","not_implemented":"new-handler/exception/failure semantics"},{"address":0x46FDE4u32,"role":"Own release boundary for known allocations","not_implemented":"Exact CRT allocation order/failure behavior and dangling pointers after address reuse; invalid releases fail"}],
            "com_boundaries":if matches!(profile,InitProfile::EngineConfig | InitProfile::VisualPrefix | InitProfile::ImageDecode | InitProfile::TextureUpload | InitProfile::UvVertices | InitProfile::UvDraw | InitProfile::UvCalibration | InitProfile::UvReadback | InitProfile::GameTables | InitProfile::FontTables | InitProfile::AudioBootstrap | InitProfile::AreaRecords | InitProfile::SceneTables | InitProfile::SystemMessages | InitProfile::PreScene | InitProfile::IntroInit | InitProfile::IntroFrame | InitProfile::TitleFrame){serde_json::json!({"object_arena":rbo_runtime::com32::OBJECT_BASE,"interfaces":[{"interface":"IID_IDirectDraw7","vtable":rbo_runtime::com32::VTABLE,"implemented_slots":[0,2,4,6,8,12,20,27]},{"interface":"IDirect3D7","vtable":rbo_runtime::com32::D3D_VTABLE,"implemented_slots":[2,3,4,6]},{"interface":"IDirect3DDevice7","vtable":rbo_runtime::com32::D3D_DEVICE_VTABLE,"implemented_slots":[2,3,4,5,6,8,10,11,13,20,26,35,37],"render_state_scope":"reviewed graphics initialization states only","texture_binding_scope":"stage0 NULL or owned texture; indexed quad command3 only"},{"interface":"IDirectDrawSurface7","vtable":rbo_runtime::com32::SURFACE_VTABLE,"implemented_slots":[2,3,5,22,25,28,29,32],"texture_facade_slots":[2,22,25,32]},{"interface":"IDirectDrawClipper","vtable":rbo_runtime::com32::CLIPPER_VTABLE,"implemented_slots":[2,8]},{"interface":"IID_IDirectInput8A","vtable":rbo_runtime::com32::INPUT_VTABLE,"implemented_slots":[2,3,4,5]},{"interface":"IDirectInputDevice8A","vtable":rbo_runtime::com32::DEVICE_VTABLE,"implemented_slots":[2,4,5,6,7,8,9,11,13,25]},{"interface":"IDirectSound8","vtable":rbo_runtime::com32::SOUND_VTABLE,"implemented_slots":[2,3,5,6]},{"interface":"IDirectSoundBuffer","vtable":rbo_runtime::com32::SOUND_BUFFER_VTABLE,"implemented_slots":[2]}],"scope":"Bounded windowed graphics preparation, checked formats/device/temporary textures, keyboard/mouse and native DirectSound8 primary-buffer probe; unimplemented COM methods fail"})}else{serde_json::Value::Null},
            "image_manifest_sha256":sha256(&std::fs::read(destination.join("image/image-manifest.json"))?)
        }))?,
    )?;
    Ok(destination)
}

#[cfg(test)]
mod instruction_tests {
    use super::*;
    #[test]
    fn zero_count_branch_does_not_test_flags_or_decrement_ecx() {
        let i=Decoder::with_ip(32,&[0xe3,2],0x401000,DecoderOptions::NONE).decode();
        let (source,terminates)=lower(&i).unwrap();
        assert!(terminates);assert!(source.contains("if m.regs[1]==0"));
        assert!(source.contains("4198404")&&source.contains("4198402"));
        assert!(!source.contains("m.flags")&&!source.contains("wrapping_sub"));
        let i=Decoder::with_ip(32,&[0xf3,0xa6],0x401000,DecoderOptions::NONE).decode();
        assert!(lower(&i).unwrap().0.contains("cmps8(true)"));
        let i=Decoder::with_ip(32,&[0xf2,0xa6],0x401000,DecoderOptions::NONE).decode();
        assert!(lower(&i).is_err());
    }
    #[test]
    fn extended_register_operand_order_and_word_fill_lowering() {
        for (bytes,expected) in [
            (&[0xd8,0xc1][..], "binary_register(0,1,rbo_runtime::x87::Binary::Add,false,false)"),
            (&[0xde,0xe9][..], "binary_register(1,0,rbo_runtime::x87::Binary::Subtract,false,true)"),
            (&[0xd9,0xc9][..], "exchange_register(1)"),
            (&[0xde,0xd9][..], "compare_register(1,2)"),
            (&[0xf3,0x66,0xab][..], "stosw(true)"),
        ] {
            let i=Decoder::with_ip(32,bytes,0x401000,DecoderOptions::NONE).decode();
            let (source,_)=lower(&i).unwrap();assert!(source.contains(expected), "{source}");
        }
    }
}

#[cfg(test)]mod dot_lowering_tests{
    use super::*;
    fn decode(bytes:&[u8])->Vec<Instruction>{Decoder::with_ip(32,bytes,0x500000,DecoderOptions::NONE).into_iter().collect()}
    #[test]fn dot_matcher_preserves_term_order_and_keeps_branch_boundaries(){
        let bytes=[0xd9,0,0xd8,9,0xd9,0x40,4,0xd8,0x49,4,0xde,0xc1,0xd9,0x1a];let code=decode(&bytes);let block=code.iter().collect::<Vec<_>>();
        let(count,text)=dot_expression(&block).unwrap().unwrap();assert_eq!(count,6);assert!(text.contains("m.try_dot32"));
        assert!(text.contains("[Some(0u32.wrapping_add(m.regs[0])),Some(0u32.wrapping_add(m.regs[1]))]"));
        assert!(text.contains("[Some(4u32.wrapping_add(m.regs[0])),Some(4u32.wrapping_add(m.regs[1]))]"));
        for end in 1..block.len(){assert!(dot_expression(&block[..end]).unwrap().is_none());}
        let mut wrong=bytes;wrong[11]=0xc2;let code=decode(&wrong);assert!(dot_expression(&code.iter().collect::<Vec<_>>()).unwrap().is_none());
        let mut wrong=bytes;wrong[13]=0x12;let code=decode(&wrong);assert!(dot_expression(&code.iter().collect::<Vec<_>>()).unwrap().is_none());
    }
    #[test]fn direct_addends_are_exact_unit_products_and_nonmatching_ops_are_not_fused(){
        let code=decode(&[0xd9,0,0xd8,0x40,4,0xd8,0x40,8,0xd9,0x1a]);let(count,text)=dot_expression(&code.iter().collect::<Vec<_>>()).unwrap().unwrap();
        assert_eq!(count,4);assert_eq!(text.matches(",None]").count(),3);
        for bytes in [&[0xd9,0,0xd8,0x30,0xd9,0x1a][..],&[0xd9,0,0xd9,0x1a][..],&[0xd9,0,0xd8,0x40,4,0xc3][..]]{
            let code=decode(bytes);assert!(dot_expression(&code.iter().collect::<Vec<_>>()).unwrap().is_none());
        }
    }
}
