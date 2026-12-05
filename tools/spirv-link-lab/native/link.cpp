// Versioned C ABI; the Rust caller supplies only local compiler output.
// No global compiler state, no file I/O, no process creation.
#include <spirv-tools/libspirv.hpp>
#include <spirv-tools/linker.hpp>
#include <spirv-tools/optimizer.hpp>
#include <spirv/unified1/spirv.hpp11>
#include <algorithm>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <memory>
#include <vector>

#if defined(_WIN32)
#define DJK_API extern "C" __declspec(dllexport)
#else
#define DJK_API extern "C" __attribute__((visibility("default")))
#endif

namespace {
using Clock = std::chrono::steady_clock;
constexpr size_t MaxWords = 16 * 1024 * 1024;
constexpr size_t MaxModules = 12; // bounded consumer + independent library groups

double ms(Clock::time_point start) {
    return std::chrono::duration<double, std::milli>(Clock::now() - start).count();
}

void diagnostic(spv_message_level_t, const char*, const spv_position_t& pos, const char* message) {
    std::fprintf(stderr, "[SPIRV LINK NATIVE/KHRONOS] word=%zu %s\n", pos.index,
                 message ? message : "(no diagnostic)");
}

bool environments(uint32_t target, spv_target_env& universal, spv_target_env& vulkan) {
    switch (target) {
    case 10: universal = SPV_ENV_UNIVERSAL_1_0; vulkan = SPV_ENV_VULKAN_1_0; return true;
    case 11: universal = SPV_ENV_UNIVERSAL_1_3; vulkan = SPV_ENV_VULKAN_1_1; return true;
    case 12: universal = SPV_ENV_UNIVERSAL_1_5; vulkan = SPV_ENV_VULKAN_1_2; return true;
    case 13: universal = SPV_ENV_UNIVERSAL_1_6; vulkan = SPV_ENV_VULKAN_1_3; return true;
    default: return false;
    }
}

bool layout_decoration(spv::Decoration decoration) {
    switch (decoration) {
    case spv::Decoration::Block:
    case spv::Decoration::BufferBlock:
    case spv::Decoration::Offset:
    case spv::Decoration::ArrayStride:
    case spv::Decoration::MatrixStride:
    case spv::Decoration::RowMajor:
    case spv::Decoration::ColMajor:
        return true;
    default:
        return false;
    }
}

bool local_storage(uint32_t storage) {
    return storage == uint32_t(spv::StorageClass::Function)
        || storage == uint32_t(spv::StorageClass::Private);
}

void copy_logical(std::vector<uint32_t>& output, uint32_t type, uint32_t id, uint32_t value) {
    output.insert(output.end(), {(4u << 16) | uint32_t(spv::Op::OpCopyLogical), type, id, value});
}

// Naga 30 emits explicit aggregate layouts for ordinary locals. SPIR-V 1.5+
// Vulkan requires implicit layouts there. Keep the original types for buffer
// access and by-value calls. Only local pointers use the undecorated copies.
bool legalize_local_layouts(const spvtools::Context& context, std::vector<uint32_t>& linked) {
    if (linked[1] < 0x00010500) return true;
    const uint32_t bound = linked[3];
    if (bound == 0 || bound > linked.size()) return false;
    std::vector<size_t> aggregate(bound);
    std::vector<bool> explicit_layout(bound), other_decoration(bound), local_type(bound);
    std::vector<uint32_t> pending;

    // Link() has already checked the binary grammar and ID references.
    for (size_t offset = 5; offset < linked.size(); offset += linked[offset] >> 16) {
        const auto* inst = linked.data() + offset;
        const auto op = spv::Op(inst[0] & 0xffff);
        switch (op) {
        case spv::Op::OpTypeStruct:
        case spv::Op::OpTypeArray:
        case spv::Op::OpTypeRuntimeArray:
            aggregate[inst[1]] = offset;
            break;
        case spv::Op::OpTypePointer:
            if (local_storage(inst[2])) pending.push_back(inst[3]);
            break;
        case spv::Op::OpDecorate:
        case spv::Op::OpMemberDecorate:
        case spv::Op::OpDecorateId: {
            const auto decoration = spv::Decoration(inst[op == spv::Op::OpMemberDecorate ? 3 : 2]);
            if (layout_decoration(decoration)) explicit_layout[inst[1]] = true;
            else other_decoration[inst[1]] = true;
            break;
        }
        case spv::Op::OpDecorateString:
        case spv::Op::OpMemberDecorateString:
            other_decoration[inst[1]] = true;
            break;
        case spv::Op::OpGroupDecorate:
        case spv::Op::OpGroupMemberDecorate:
        case spv::Op::OpTypeUntypedPointerKHR:
            // These are outside Naga's typed, directly decorated output.
            // Keep the original module and let the normal validator decide.
            return true;
        default:
            break;
        }
    }

    bool needs_fix = false;
    while (!pending.empty()) {
        const auto type = pending.back();
        pending.pop_back();
        if (local_type[type] || aggregate[type] == 0) continue;
        local_type[type] = true;
        needs_fix |= explicit_layout[type];
        const auto* inst = linked.data() + aggregate[type];
        const size_t end = spv::Op(inst[0] & 0xffff) == spv::Op::OpTypeStruct ? inst[0] >> 16 : 3;
        pending.insert(pending.end(), inst + 2, inst + end);
    }
    if (!needs_fix) return true;

    std::vector<uint32_t> value_type(bound);
    const auto record_types = [](void* user, const spv_parsed_instruction_t* inst) {
        auto& types = *static_cast<std::vector<uint32_t>*>(user);
        if (inst->result_id >= types.size() || inst->type_id >= types.size()) return SPV_ERROR_INVALID_ID;
        if (inst->result_id) types[inst->result_id] = inst->type_id;
        return SPV_SUCCESS;
    };
    if (spvBinaryParse(context.CContext(), &value_type, linked.data(), linked.size(),
                       nullptr, record_types, nullptr) != SPV_SUCCESS) return false;

    uint32_t next_id = bound;
    std::vector<uint32_t> implicit_type(bound), local_pointer_type(bound), implicit_constant(bound);
    std::vector<uint32_t> output(linked.begin(), linked.begin() + 5);
    output.reserve(linked.size());
    const auto implicit_or_original = [&implicit_type](uint32_t type) {
        return implicit_type[type] ? implicit_type[type] : type;
    };
    const auto pointee = [&local_pointer_type, &value_type](uint32_t pointer) {
        return local_pointer_type[value_type[pointer]];
    };

    for (size_t offset = 5; offset < linked.size();) {
        const auto* inst = linked.data() + offset;
        const size_t count = inst[0] >> 16;
        const auto op = spv::Op(inst[0] & 0xffff);
        offset += count;

        if (op == spv::Op::OpStore) {
            if (const auto type = pointee(inst[1])) {
                const auto id = next_id++;
                copy_logical(output, type, id, inst[2]);
                const auto start = output.size();
                output.insert(output.end(), inst, inst + count);
                output[start + 2] = id;
                if (output.size() > MaxWords) return false;
                continue;
            }
        }
        if (op == spv::Op::OpCopyMemory && pointee(inst[1]) != pointee(inst[2])) return false;
        if (op == spv::Op::OpCopyMemorySized && (pointee(inst[1]) || pointee(inst[2]))) return false;

        const auto start = output.size();
        output.insert(output.end(), inst, inst + count);
        switch (op) {
        case spv::Op::OpTypeStruct:
        case spv::Op::OpTypeArray:
        case spv::Op::OpTypeRuntimeArray: {
            const auto type = inst[1];
            if (!local_type[type]) break;
            const auto end = op == spv::Op::OpTypeStruct ? count : 3;
            if (!explicit_layout[type] && std::none_of(inst + 2, inst + end,
                    [&implicit_type](uint32_t member) { return implicit_type[member] != 0; })) break;
            if (other_decoration[type]) return false;
            const auto clone = output.size();
            output.insert(output.end(), inst, inst + count);
            output[clone + 1] = implicit_type[type] = next_id++;
            for (size_t i = 2; i < end; ++i) output[clone + i] = implicit_or_original(inst[i]);
            break;
        }
        case spv::Op::OpTypePointer:
            if (local_storage(inst[2]) && implicit_type[inst[3]]) {
                output[start + 3] = local_pointer_type[inst[1]] = implicit_type[inst[3]];
            }
            break;
        case spv::Op::OpConstantNull:
        case spv::Op::OpConstantComposite:
        case spv::Op::OpSpecConstantComposite:
        case spv::Op::OpUndef:
            if (const auto type = implicit_type[inst[1]]) {
                const auto clone = output.size();
                output.insert(output.end(), inst, inst + count);
                for (size_t i = 3; i < count; ++i) {
                    if (!implicit_type[value_type[inst[i]]]) continue;
                    if (!(output[clone + i] = implicit_constant[inst[i]])) {
                        output.resize(clone);
                        break;
                    }
                }
                if (output.size() == clone) break;
                output[clone + 1] = type;
                output[clone + 2] = implicit_constant[inst[2]] = next_id++;
            }
            break;
        case spv::Op::OpVariable:
            if (count > 4 && local_pointer_type[inst[1]]) {
                if (!(output[start + 4] = implicit_constant[inst[4]])) return false;
            }
            break;
        case spv::Op::OpLoad:
            if (const auto type = pointee(inst[3])) {
                const auto id = next_id++;
                output[start + 1] = type;
                output[start + 2] = id;
                copy_logical(output, inst[1], inst[2], id);
            }
            break;
        default:
            break;
        }
        if (output.size() > MaxWords) return false;
    }
    output[3] = next_id;
    linked.swap(output);
    return true;
}
}

// Return codes: 0 success; 1 bad input; 2 input validation; 3 linking;
// 4 Vulkan legalization/validation; 5 optional optimization; 6 unexpected exception.
// The output is owned by this DLL and must be released using the paired free.
DJK_API int djk_spirv_link_v1(const uint32_t* const* modules, const size_t* lengths,
                            size_t count, uint32_t target, uint32_t inline_functions,
                            uint32_t** output, size_t* output_length) noexcept {
    if (!output || !output_length) return 1;
    *output = nullptr;
    *output_length = 0;
    if (!modules || !lengths || count < 2 || count > MaxModules || inline_functions > 1) return 1;
    try {
        spv_target_env universal, vulkan;
        if (!environments(target, universal, vulkan)) return 1;
        const auto start = Clock::now();
        spvtools::SpirvTools input_validator(universal);
        input_validator.SetMessageConsumer(diagnostic);
        if (!input_validator.IsValid()) return 2;
        size_t total_words = 0;
        for (size_t i = 0; i < count; ++i) {
            if (!modules[i] || lengths[i] < 5 || lengths[i] > MaxWords - total_words) return 1;
            total_words += lengths[i];
            // Linkage is legal in intermediate universal SPIR-V, not in a
            // final Vulkan shader. Validate the intermediate form separately.
            if (!input_validator.Validate(modules[i], lengths[i])) return 2;
        }
        const double input_ms = ms(start);
        const auto link_start = Clock::now();
        spvtools::Context context(universal);
        context.SetMessageConsumer(diagnostic);
        spvtools::LinkerOptions options;
        options.SetCreateLibrary(false);
        options.SetAllowPartialLinkage(false);
        options.SetVerifyIds(true);
        std::vector<uint32_t> linked;
        if (spvtools::Link(context, modules, lengths, count, &linked, options) != SPV_SUCCESS) return 3;
        const double link_ms = ms(link_start);
        if (linked.size() < 5 || linked.size() > MaxWords) return 3;
        const auto layout_start = Clock::now();
        if (!legalize_local_layouts(context, linked)) {
            std::fputs("[SPIRV LINK NATIVE/KHRONOS] unsupported local aggregate layout\n", stderr);
            return 4;
        }
        const double layout_ms = ms(layout_start);
        double opt_ms = 0.0;
        if (inline_functions) {
            const auto opt_start = Clock::now();
            spvtools::Optimizer optimizer(vulkan);
            optimizer.SetMessageConsumer(diagnostic);
            // Deliberately NOT the general performance pipeline. Test this
            // separately: exhaustive inlining can inflate a large shader.
            optimizer.RegisterPass(spvtools::CreateInlineExhaustivePass());
            optimizer.RegisterPass(spvtools::CreateEliminateDeadFunctionsPass());
            std::vector<uint32_t> optimized;
            if (!optimizer.Run(linked.data(), linked.size(), &optimized)) return 5;
            linked.swap(optimized);
            opt_ms = ms(opt_start);
        }
        if (linked.size() < 5 || linked.size() > MaxWords) return 4;
        const auto validate_start = Clock::now();
        spvtools::SpirvTools final_validator(vulkan);
        final_validator.SetMessageConsumer(diagnostic);
        // Conservative standard layout validation. If the exact wgpu output
        // relies on an optional device layout feature, fail rather than guess.
        if (!final_validator.IsValid() || !final_validator.Validate(linked)) return 4;
        const double validate_ms = ms(validate_start);
        auto owned = std::make_unique<uint32_t[]>(linked.size());
        std::copy(linked.begin(), linked.end(), owned.get());
        *output_length = linked.size();
        *output = owned.release();
        std::fprintf(stderr, "[SPIRV LINK NATIVE/KHRONOS] input_validate_ms=%.3f link_ms=%.3f local_layout_ms=%.3f opt_ms=%.3f final_validate_ms=%.3f\n",
                     input_ms, link_ms, layout_ms, opt_ms, validate_ms);
        return 0;
    } catch (...) {
        return 6;
    }
}

DJK_API void djk_spirv_free_v1(uint32_t* words) noexcept { delete[] words; }
