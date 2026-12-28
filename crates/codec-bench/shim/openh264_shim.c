/* The few openh264 decoder calls the measure needs. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <wels/codec_api.h>

void *fw_openh264_open(void) {
	ISVCDecoder *decoder = NULL;
	if (WelsCreateDecoder(&decoder) != 0 || decoder == NULL) return NULL;
	SDecodingParam parameters;
	memset(&parameters, 0, sizeof parameters);
	parameters.uiTargetDqLayer = 255;
	parameters.eEcActiveIdc = ERROR_CON_SLICE_COPY;
	parameters.sVideoProperty.eVideoBsType = VIDEO_BITSTREAM_AVC;
	int quiet = WELS_LOG_QUIET;
	(*decoder)->SetOption(decoder, DECODER_OPTION_TRACE_LEVEL, &quiet);
	if ((*decoder)->Initialize(decoder, &parameters) != 0) {
		WelsDestroyDecoder(decoder);
		return NULL;
	}
	return decoder;
}

/* Hands a picture over, if there is one: 1, else 0. */
static int give(unsigned char **pictures, const SBufferInfo *info, const uint8_t **planes, int *strides,
                int *width, int *height) {
	if (info->iBufferStatus != 1 || pictures[0] == NULL) return 0;
	for (int plane = 0; plane < 3; plane++) planes[plane] = pictures[plane];
	strides[0] = info->UsrData.sSystemBuffer.iStride[0];
	strides[1] = strides[2] = info->UsrData.sSystemBuffer.iStride[1];
	*width = info->UsrData.sSystemBuffer.iWidth;
	*height = info->UsrData.sSystemBuffer.iHeight;
	return 1;
}

/* Decodes one access unit: 1 with a picture, 0 without, -1 on an error without a picture. Planes stay
 * valid until the next call. */
int fw_openh264_decode(void *handle, const uint8_t *data, int length, const uint8_t **planes,
                       int *strides, int *width, int *height) {
	ISVCDecoder *decoder = handle;
	SBufferInfo info;
	memset(&info, 0, sizeof info);
	unsigned char *pictures[3] = {NULL, NULL, NULL};
	DECODING_STATE state = (*decoder)->DecodeFrameNoDelay(decoder, data, length, pictures, &info);
	if (give(pictures, &info, planes, strides, width, height)) return 1;
	return state == dsErrorFree ? 0 : -1;
}

/* After the last unit: 1 with a picture still held, 0 when there is none left. */
int fw_openh264_flush(void *handle, const uint8_t **planes, int *strides, int *width, int *height) {
	ISVCDecoder *decoder = handle;
	int held = 0;
	(*decoder)->GetOption(decoder, DECODER_OPTION_NUM_OF_FRAMES_REMAINING_IN_BUFFER, &held);
	if (held <= 0) return 0;
	SBufferInfo info;
	memset(&info, 0, sizeof info);
	unsigned char *pictures[3] = {NULL, NULL, NULL};
	(*decoder)->FlushFrame(decoder, pictures, &info);
	return give(pictures, &info, planes, strides, width, height);
}

void fw_openh264_close(void *handle) {
	ISVCDecoder *decoder = handle;
	(*decoder)->Uninitialize(decoder);
	WelsDestroyDecoder(decoder);
}
