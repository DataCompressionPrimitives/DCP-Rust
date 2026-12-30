//! Small quantized SIREN-style coordinate network demo trained with deterministic GD.

const HIDDEN: usize = 16;
const EPOCHS: usize = 1500;
const LEARNING_RATE: f64 = 0.05;
const TRAIN_SAMPLES: usize = 65;
const PI: f64 = std::f64::consts::PI;

/// Quantized trained model.
#[derive(Clone, Debug)]
pub struct Model {
    input_weights: Vec<u8>,
    input_biases: Vec<u8>,
    output_weights: Vec<u8>,
    initial_loss: f64,
    final_loss: f64,
}

impl Model {
    pub fn evaluate(&self, x: f64) -> f64 {
        let mut sum = 0.0f64;
        for neuron in 0..HIDDEN {
            sum += dequantize(self.output_weights[neuron])
                * (dequantize(self.input_weights[neuron]) * x
                    + dequantize(self.input_biases[neuron]))
                .sin();
        }
        sum
    }

    pub fn initial_loss(&self) -> f64 {
        self.initial_loss
    }

    pub fn final_loss(&self) -> f64 {
        self.final_loss
    }

    pub fn parameter_count(&self) -> usize {
        self.input_weights.len() + self.input_biases.len() + self.output_weights.len()
    }
}

pub fn train() -> Model {
    let mut input_weights = vec![0.0f64; HIDDEN];
    let mut input_biases = vec![0.0f64; HIDDEN];
    let mut output_weights = vec![0.0f64; HIDDEN];
    for neuron in 0..HIDDEN {
        input_weights[neuron] = PI * (1.0 + (neuron % 4) as f64 * 0.5);
        input_biases[neuron] = (neuron as f64 * 1.7).sin() * 0.5;
        output_weights[neuron] = (neuron as f64 * 0.9).cos() / HIDDEN as f64;
    }
    let mut inputs = vec![0.0f64; TRAIN_SAMPLES];
    let mut targets = vec![0.0f64; TRAIN_SAMPLES];
    for sample in 0..TRAIN_SAMPLES {
        inputs[sample] = -1.0 + 2.0 * sample as f64 / (TRAIN_SAMPLES - 1) as f64;
        targets[sample] = (PI * inputs[sample]).sin();
    }
    let initial_loss = loss(
        &input_weights,
        &input_biases,
        &output_weights,
        &inputs,
        &targets,
    );
    let mut input_gradient = vec![0.0f64; HIDDEN];
    let mut bias_gradient = vec![0.0f64; HIDDEN];
    let mut output_gradient = vec![0.0f64; HIDDEN];
    for _epoch in 0..EPOCHS {
        input_gradient.fill(0.0);
        bias_gradient.fill(0.0);
        output_gradient.fill(0.0);
        for sample in 0..TRAIN_SAMPLES {
            let x = inputs[sample];
            let mut prediction = 0.0f64;
            let mut activations = [0.0f64; HIDDEN];
            for neuron in 0..HIDDEN {
                let pre_activation = input_weights[neuron] * x + input_biases[neuron];
                activations[neuron] = pre_activation.sin();
                prediction += output_weights[neuron] * activations[neuron];
            }
            let error = prediction - targets[sample];
            for neuron in 0..HIDDEN {
                output_gradient[neuron] += error * activations[neuron];
                let derivative = output_weights[neuron]
                    * (input_weights[neuron] * x + input_biases[neuron]).cos();
                input_gradient[neuron] += error * derivative * x;
                bias_gradient[neuron] += error * derivative;
            }
        }
        let scale = LEARNING_RATE / TRAIN_SAMPLES as f64;
        for neuron in 0..HIDDEN {
            output_weights[neuron] -= scale * output_gradient[neuron];
            input_weights[neuron] -= scale * input_gradient[neuron];
            input_biases[neuron] -= scale * bias_gradient[neuron];
        }
    }
    let final_loss = loss(
        &input_weights,
        &input_biases,
        &output_weights,
        &inputs,
        &targets,
    );
    let mut quantized_input_weights = vec![0u8; HIDDEN];
    let mut quantized_input_biases = vec![0u8; HIDDEN];
    let mut quantized_output_weights = vec![0u8; HIDDEN];
    for neuron in 0..HIDDEN {
        quantized_input_weights[neuron] = quantize(input_weights[neuron]);
        quantized_input_biases[neuron] = quantize(input_biases[neuron]);
        quantized_output_weights[neuron] = quantize(output_weights[neuron]);
    }
    Model {
        input_weights: quantized_input_weights,
        input_biases: quantized_input_biases,
        output_weights: quantized_output_weights,
        initial_loss,
        final_loss,
    }
}

fn loss(
    input_weights: &[f64],
    input_biases: &[f64],
    output_weights: &[f64],
    inputs: &[f64],
    targets: &[f64],
) -> f64 {
    let mut loss = 0.0f64;
    for sample in 0..inputs.len() {
        let mut prediction = 0.0f64;
        for neuron in 0..HIDDEN {
            prediction += output_weights[neuron]
                * (input_weights[neuron] * inputs[sample] + input_biases[neuron]).sin();
        }
        let error = prediction - targets[sample];
        loss += error * error;
    }
    loss / inputs.len() as f64
}

fn quantize(value: f64) -> u8 {
    let clamped = value.clamp(-1.5, 1.5);
    let rounded = (clamped + 1.5) / 3.0 * 255.0 - 128.0;
    (rounded + 0.5).floor() as i64 as u8
}

fn dequantize(value: u8) -> f64 {
    ((f64::from(value) + 128.0) / 255.0) * 3.0 - 1.5
}
