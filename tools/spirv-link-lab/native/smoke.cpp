// Standalone fixture: no game, GPU, Naga or driver needed. The consumer and
// library are assembled independently; both link policies and a missing export
// are checked against the actual versioned DLL ABI.
#include <spirv-tools/libspirv.hpp>
#include <cstdint>
#include <cstddef>
#include <cstdio>
#include <string>
#include <vector>
#if defined(_WIN32)
#define DJK_IMPORT extern "C" __declspec(dllimport)
#else
#define DJK_IMPORT extern "C"
#endif
DJK_IMPORT int djk_spirv_link_v1(const uint32_t* const*, const size_t*, size_t,
                                uint32_t, uint32_t, uint32_t**, size_t*) noexcept;
DJK_IMPORT void djk_spirv_free_v1(uint32_t*) noexcept;

const char* consumer = R"(
OpCapability Shader
OpCapability Linkage
OpMemoryModel Logical GLSL450
OpEntryPoint Fragment %main "main" %out
OpExecutionMode %main OriginUpperLeft
OpDecorate %twice LinkageAttributes "djk_test_twice" Import
OpDecorate %out Location 0
%void = OpTypeVoid
%float = OpTypeFloat 32
%vec4 = OpTypeVector %float 4
%fn = OpTypeFunction %float %float
%mainfn = OpTypeFunction %void
%outptr = OpTypePointer Output %vec4
%one = OpConstant %float 1
%out = OpVariable %outptr Output
%twice = OpFunction %float None %fn
%param = OpFunctionParameter %float
OpFunctionEnd
%main = OpFunction %void None %mainfn
%entry = OpLabel
%x = OpFunctionCall %float %twice %one
%color = OpCompositeConstruct %vec4 %x %x %x %one
OpStore %out %color
OpReturn
OpFunctionEnd
)";
const char* library = R"(
OpCapability Shader
OpCapability Linkage
OpMemoryModel Logical GLSL450
OpDecorate %twice LinkageAttributes "djk_test_twice" Export
%float = OpTypeFloat 32
%fn = OpTypeFunction %float %float
%helper = OpFunction %float None %fn
%arg = OpFunctionParameter %float
%entry = OpLabel
%sum = OpFAdd %float %arg %arg
OpReturnValue %sum
OpFunctionEnd
%twice = OpFunction %float None %fn
%param = OpFunctionParameter %float
%body = OpLabel
%result = OpFunctionCall %float %helper %param
OpReturnValue %result
OpFunctionEnd
)";
// A by-value struct ABI and shared UBO. The consumer also copies the UBO's
// nested array to a function-local variable, as Naga does. The linked output
// needs separate layoutless local types while preserving the UBO's layout.
const char* resource_consumer = R"(
OpCapability Shader
OpCapability Linkage
OpMemoryModel Logical GLSL450
OpEntryPoint Fragment %main "main" %out %data
OpExecutionMode %main OriginUpperLeft
OpDecorate %out Location 0
OpDecorate %data DescriptorSet 0
OpDecorate %data Binding 0
OpDecorate %data LinkageAttributes "djk_test_data" Export
OpDecorate %read LinkageAttributes "djk_test_read" Import
OpDecorate %ubo Block
OpDecorate %records ArrayStride 16
OpMemberDecorate %ubo 0 Offset 0
OpMemberDecorate %value 0 Offset 0
OpMemberDecorate %value 1 Offset 4
%void = OpTypeVoid
%float = OpTypeFloat 32
%uint = OpTypeInt 32 0
%vec4 = OpTypeVector %float 4
%value = OpTypeStruct %float %float
%two = OpConstant %uint 2
%records = OpTypeArray %value %two
%ubo = OpTypeStruct %records
%uniformptr = OpTypePointer Uniform %ubo
%recordsptr = OpTypePointer Uniform %records
%localptr = OpTypePointer Function %records
%localvalueptr = OpTypePointer Function %value
%outptr = OpTypePointer Output %vec4
%fn = OpTypeFunction %float %value
%mainfn = OpTypeFunction %void
%zero = OpConstant %uint 0
%one = OpConstant %float 1
%empty = OpConstantNull %records
%out = OpVariable %outptr Output
%data = OpVariable %uniformptr Uniform
%read = OpFunction %float None %fn
%arg = OpFunctionParameter %value
OpFunctionEnd
%main = OpFunction %void None %mainfn
%entry = OpLabel
%local = OpVariable %localptr Function %empty
%source = OpAccessChain %recordsptr %data %zero
%loaded = OpLoad %records %source
OpStore %local %loaded
%first = OpAccessChain %localvalueptr %local %zero
%record = OpLoad %value %first
%result = OpFunctionCall %float %read %record
%color = OpCompositeConstruct %vec4 %result %result %result %one
OpStore %out %color
OpReturn
OpFunctionEnd
)";
const char* resource_library = R"(
OpCapability Shader
OpCapability Linkage
OpMemoryModel Logical GLSL450
OpDecorate %data DescriptorSet 0
OpDecorate %data Binding 0
OpDecorate %data LinkageAttributes "djk_test_data" Import
OpDecorate %read LinkageAttributes "djk_test_read" Export
OpDecorate %ubo Block
OpDecorate %records ArrayStride 16
OpMemberDecorate %ubo 0 Offset 0
OpMemberDecorate %value 0 Offset 0
OpMemberDecorate %value 1 Offset 4
%float = OpTypeFloat 32
%uint = OpTypeInt 32 0
%bool = OpTypeBool
%value = OpTypeStruct %float %float
%two = OpConstant %uint 2
%records = OpTypeArray %value %two
%ubo = OpTypeStruct %records
%uniformptr = OpTypePointer Uniform %ubo
%fieldptr = OpTypePointer Uniform %float
%fn = OpTypeFunction %float %value
%zero = OpConstant %uint 0
%data = OpVariable %uniformptr Uniform
%read = OpFunction %float None %fn
%arg = OpFunctionParameter %value
%entry = OpLabel
%a = OpCompositeExtract %float %arg 0
%b = OpCompositeExtract %float %arg 1
%field = OpAccessChain %fieldptr %data %zero %zero %zero
%loaded = OpLoad %float %field
%cond = OpFOrdGreaterThan %bool %a %b
OpSelectionMerge %merge None
OpBranchConditional %cond %yes %no
%yes = OpLabel
%added = OpFAdd %float %a %loaded
OpBranch %merge
%no = OpLabel
%scaled = OpFMul %float %b %loaded
OpBranch %merge
%merge = OpLabel
%result = OpPhi %float %added %yes %scaled %no
OpReturnValue %result
OpFunctionEnd
)";

bool one_uniform_variable(const uint32_t* words, size_t count) {
    unsigned uniforms = 0;
    for (size_t offset = 5; offset < count;) {
        const size_t len = words[offset] >> 16;
        if (!len || len > count - offset) return false;
        // OpVariable = 59, StorageClass::Uniform = 2.
        if ((words[offset] & 0xffffu) == 59u && len >= 4 && words[offset + 3] == 2u) ++uniforms;
        offset += len;
    }
    return uniforms == 1;
}

bool resource_smoke() {
    spvtools::SpirvTools assembler(SPV_ENV_UNIVERSAL_1_5);
    spvtools::SpirvTools validator(SPV_ENV_VULKAN_1_2);
    std::vector<uint32_t> a, b;
    if (!assembler.Assemble(resource_consumer, &a) || !assembler.Assemble(resource_library, &b)) return false;
    const uint32_t* inputs[] = {a.data(), b.data()};
    size_t sizes[] = {a.size(), b.size()};
    for (uint32_t policy : {0u, 1u}) {
        uint32_t* result = nullptr; size_t count = 0;
        const int status = djk_spirv_link_v1(inputs, sizes, 2, 12, policy, &result, &count);
        const bool ok = status == 0 && result && count >= 5 && validator.Validate(result, count)
            && one_uniform_variable(result, count);
        djk_spirv_free_v1(result);
        if (!ok) { std::fprintf(stderr, "resource link smoke failed: inline=%u status=%d\n", policy, status); return false; }
    }
    std::string mismatch(resource_library);
    const std::string correct = "OpDecorate %data Binding 0";
    const auto pos = mismatch.find(correct);
    if (pos == std::string::npos) return false;
    mismatch.replace(pos, correct.size(), "OpDecorate %data Binding 1");
    std::vector<uint32_t> bad;
    if (!assembler.Assemble(mismatch, &bad)) return false;
    inputs[1] = bad.data(); sizes[1] = bad.size();
    uint32_t* result = nullptr; size_t count = 0;
    const int status = djk_spirv_link_v1(inputs, sizes, 2, 12, 0, &result, &count);
    const bool rejected = status != 0 && result == nullptr && count == 0;
    djk_spirv_free_v1(result);
    return rejected;
}

int main() {
    spvtools::SpirvTools assembler(SPV_ENV_UNIVERSAL_1_3);
    assembler.SetMessageConsumer([](spv_message_level_t, const char*, const spv_position_t& p, const char* msg) {
        std::fprintf(stderr, "fixture word=%zu %s\n", p.index, msg ? msg : "");
    });
    std::vector<uint32_t> a, b;
    if (!assembler.Assemble(consumer, &a) || !assembler.Assemble(library, &b)) return 1;
    const uint32_t* inputs[] = {a.data(), b.data()};
    size_t sizes[] = {a.size(), b.size()};
    spvtools::SpirvTools validator(SPV_ENV_VULKAN_1_1);
    for (uint32_t inline_mode : {0u, 1u}) {
        uint32_t* result = nullptr; size_t count = 0;
        int status = djk_spirv_link_v1(inputs, sizes, 2, 11, inline_mode, &result, &count);
        bool ok = status == 0 && result && count >= 5 && validator.Validate(result, count);
        djk_spirv_free_v1(result);
        if (!ok) { std::fprintf(stderr, "link smoke failed: inline=%u status=%d\n", inline_mode, status); return 2; }
    }
    // Valid library with a different export name must not resolve the import.
    std::string mismatch(library);
    const auto pos = mismatch.find("djk_test_twice");
    if (pos == std::string::npos) return 3;
    mismatch.replace(pos, sizeof("djk_test_twice")-1, "djk_wrong_symbol");
    std::vector<uint32_t> bad;
    if (!assembler.Assemble(mismatch, &bad)) return 3;
    inputs[1] = bad.data(); sizes[1] = bad.size();
    uint32_t* result = nullptr; size_t count = 0;
    const int failed = djk_spirv_link_v1(inputs, sizes, 2, 11, 0, &result, &count);
    const bool rejected = failed != 0 && result == nullptr && count == 0;
    djk_spirv_free_v1(result);
    if (!rejected) return 4;
    if (!resource_smoke()) return 5;
    std::puts("DinurdoJK native SPIR-V link smoke PASS (including resource ABI and local layouts)");
    return 0;
}
